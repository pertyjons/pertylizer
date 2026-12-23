//! Engine consumers and dependencies stay within the approved boundaries.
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

/// Permanent development frontend, outside the shipping application.
const STUDIO: &str = "pertylizer-studio";

/// V1 uses the engine for measurements and opt-in lowering and mixed builds.
///
/// EVD-0014 compares V1 against V2, and EVD-0016 embeds the V2 quantum in its
/// release-platform artifact. Neither can do that without linking the
/// experimental crate into a non-shipping target. Cargo forbids an optional
/// dev-dependency, so the exception has to be named here instead.
const V1_APPLICATION: &str = "pertylizer";

/// Project's physical-clock oracle is test-only; its normal model stays independent.
const PROJECT_CONFORMANCE_CONSUMER: &str = "synth_project_v2";
const V1_IMPORT_CONSUMER: &str = "synth_v1_import";
const PROJECT_CONFORMANCE_DECLARATION: &str =
    r#"synth_engine_v2 = { path = "../synth_engine_v2", default-features = false }"#;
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
    let consumer = repo_root().join("crates").join(V1_APPLICATION);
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
    let consumer = repo_root().join("crates").join(V1_APPLICATION);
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
/// Resolve opt-in consumers as well as the renderer present in the default graph.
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
        .filter(|line| !line.is_empty())
        .map(|line| {
            line.trim_start_matches(['└', '├', '─', '│', ' '])
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_owned()
        })
        // The kind headers `cargo tree` prints between groups (at any depth).
        .filter(|name| !name.is_empty() && !name.starts_with('['))
        // The same approved package can occur through several dev-only paths.
        // Count consumers, not traversal paths, without widening the allowlist.
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// A resolved workspace graph includes aliases and inherited dependencies.
#[test]
fn only_studio_and_its_renderer_use_the_engine_by_default() {
    let shipping = dependents("normal");
    assert_eq!(shipping, [STUDIO, "synth_native_render"]);
    // Check build dependencies independently of ordinary runtime edges.
    let building = dependents("build");
    assert!(
        building.is_empty(),
        "these crates reach the experimental crate through a build-dependency edge: \
         {building:?}"
    );
}

/// Studio and the named dev-dependencies are the complete default set.
///
/// The dev edge is where the measurement exceptions live: EVD-0014 requires
/// both engines in one binary, while EVD-0016 reads V2's quantum. Cargo forbids
/// an optional dev-dependency, so a feature gate is not available. Resolved by
/// Cargo for the same reason as above.
#[test]
fn only_named_nonshipping_consumers_reach_it_by_default() {
    assert!(
        !read(&repo_root().join("crates/synth_native_files/Cargo.toml"))
            .contains("synth_engine_v2")
    );
    let all = dependents("normal,build,dev");
    assert_eq!(
        all,
        vec![
            V1_APPLICATION.to_owned(),
            STUDIO.to_owned(),
            "synth_native_files".to_owned(),
            "synth_native_render".to_owned(),
            PROJECT_CONFORMANCE_CONSUMER.to_owned(),
            V1_IMPORT_CONSUMER.to_owned(),
        ],
        "the native file service reaches the engine only through the named project and importer test oracles"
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
            "tests/document/exact_conformance.rs".to_owned(),
            "tests/document/frame_projection.rs".to_owned(),
            "tests/document/mod_matrix_conformance.rs".to_owned(),
            "tests/document/project_clock.rs".to_owned(),
            "tests/document/revision_conformance.rs".to_owned(),
            "tests/document/saved_logical_parameter_sources.rs".to_owned(),
            "tests/document/saved_script_graph.rs".to_owned(),
            "tests/document/saved_script_graph/admission.rs".to_owned(),
            "tests/document/saved_script_graph/fixtures.rs".to_owned(),
            "tests/document/saved_script_graph/native_lfo.rs".to_owned(),
            "tests/document/saved_script_graph/refusals.rs".to_owned(),
            "tests/document/saved_scripts.rs".to_owned(),
            "tests/document/script_binding_constant_conformance.rs".to_owned(),
            "tests/document/script_parameter_values_conformance.rs".to_owned(),
            "tests/observation_digest.rs".to_owned(),
            "tests/recording_exact.rs".to_owned(),
            "tests/sampler_runtime_bridge.rs".to_owned(),
            "tests/support/derived_pcm_render.rs".to_owned(),
            "tests/support/exact_recording_backend.rs".to_owned(),
            "tests/support/native_sampler_map_runtime_probe.rs".to_owned(),
            "tests/support/owned_patch_application.rs".to_owned(),
            "tests/support/owned_patch_cases.rs".to_owned(),
            "tests/support/owned_patch_core_original.rs".to_owned(),
            "tests/support/owned_patch_core_storage_tests.rs".to_owned(),
            "tests/support/owned_patch_effects_original.rs".to_owned(),
            "tests/support/owned_patch_graph_aux_original.rs".to_owned(),
            "tests/support/owned_patch_ir_original.rs".to_owned(),
            "tests/support/owned_patch_ir_storage_tests.rs".to_owned(),
            "tests/support/owned_patch_pcm.rs".to_owned(),
            "tests/support/owned_patch_pcm_tests.rs".to_owned(),
            "tests/support/owned_patch_program_storage_tests.rs".to_owned(),
            "tests/support/owned_patch_project_graph_tests.rs".to_owned(),
            "tests/support/owned_patch_runtime.rs".to_owned(),
            "tests/support/owned_patch_runtime_capture.rs".to_owned(),
            "tests/support/owned_patch_runtime_capture_tests.rs".to_owned(),
            "tests/support/owned_patch_runtime_family.rs".to_owned(),
            "tests/support/owned_patch_runtime_running_tests.rs".to_owned(),
            "tests/support/owned_patch_runtime_tests.rs".to_owned(),
            "tests/support/owned_patch_sampler_original.rs".to_owned(),
            "tests/support/owned_patch_source_storage_tests.rs".to_owned(),
            "tests/support/sampler_bank_original.rs".to_owned(),
            "tests/support/sampler_bank_rate_tests.rs".to_owned(),
            "tests/support/standalone_template_runtime_probe.rs".to_owned(),
            "tests/tuning.rs".to_owned(),
        ],
        "only the named integration conformance tests may name Sound Core; normal model sources may not"
    );
    for (include, callers) in [
        (
            "owned_patch_comparison.rs",
            &["crates/synth_v1_import/tests/support/v1_cases.rs"][..],
        ),
        (
            "owned_patch_subtractive.rs",
            &["crates/synth_v1_import/tests/support/v1_cases.rs"][..],
        ),
        (
            "derived_pcm_render.rs",
            &["crates/synth_project_v2/tests/derived_pcm.rs"][..],
        ),
        (
            "sampler_bank_rate_tests.rs",
            &["crates/synth_native_render/src/sampler_core_bridge.rs"][..],
        ),
        (
            "standalone_template_runtime_probe.rs",
            &[
                "crates/synth_project_v2/tests/sampler_runtime_bridge.rs",
                "crates/synth_v1_import/tests/v1_owned_patch_bridge.rs",
            ][..],
        ),
        (
            "native_sampler_map_runtime_probe.rs",
            &["crates/synth_project_v2/tests/sampler_runtime_bridge.rs"][..],
        ),
    ] {
        let expected: Vec<std::path::PathBuf> =
            callers.iter().map(std::path::PathBuf::from).collect();
        assert_eq!(line_leading_helper_callers(include), expected);
    }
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
    let consumer = repo_root().join("crates").join(V1_APPLICATION);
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

/// Enabling legacy lowering adds the legacy app alongside Studio's native renderer.
#[test]
fn enabling_lowering_adds_the_legacy_app_beside_the_studio_renderer() {
    let shipping = dependents_with_features("normal", &[LOWERING_FEATURE]);
    assert_eq!(
        shipping,
        [V1_APPLICATION, STUDIO, "synth_native_render"],
        "the optional lowering feature adds only the legacy app"
    );

    // Legacy lowering must not create any build dependency.
    let building = dependents_with_features("build", &[LOWERING_FEATURE]);
    assert!(
        building.is_empty(),
        "`{LOWERING_FEATURE}` created a build-dependency edge: {building:?}"
    );
}

/// All features together must leave the set of normal engine consumers closed.
#[test]
fn all_features_keep_only_the_three_approved_engine_consumers() {
    let shipping = dependents_with_flags("normal", &["--all-features"]);
    assert_eq!(
        shipping,
        [V1_APPLICATION, STUDIO, "synth_native_render"],
        "only Studio, its renderer and optional legacy lowering reach the engine"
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
            .join(V1_APPLICATION)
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

/// Cargo's resolved root packages, either the default set or all members.
fn root_packages(selection: &[&str]) -> Vec<String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let output = std::process::Command::new(cargo)
        .args(["tree", "--locked"])
        .args(selection)
        .args([
            "--depth", "0", "--edges", "normal", "--prefix", "none", "--format", "{p}", "--color",
            "never",
        ])
        .current_dir(repo_root())
        .output()
        .expect("cargo tree runs");
    assert!(
        output.status.success(),
        "cargo tree {selection:?} --depth 0 failed: {}",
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

/// Pin the current release workflow's build commands and the assembly scripts'
/// literal release paths. This checks the repository's conventions, not arbitrary
/// shell expansion or the contents of a generated release archive.
#[test]
fn studio_is_the_development_default_and_v1_is_packaged() {
    assert_eq!(root_packages(&[]), [STUDIO]);
    let workflow = read(&repo_root().join(".github/workflows/build.yml"));
    assert!(!workflow.contains(STUDIO), "release workflow names Studio");
    let builds: Vec<_> = workflow
        .lines()
        .map(str::trim)
        .filter(|line| line.contains("cargo b"))
        .collect();
    let expected = [
        "run: cargo build --release -p pertylizer",
        "run: cargo build --release --manifest-path visualizer/Cargo.toml",
    ];
    assert_eq!(builds, expected.repeat(3), "check the three release builds");

    for (script, source, count) in [
        ("packaging/assemble.sh", "cp target/release/pertylizer ", 2),
        (
            "packaging/assemble.ps1",
            "Copy-Item target/release/pertylizer.exe ",
            1,
        ),
    ] {
        let assembly = read(&repo_root().join(script)).replace('\\', "/");
        assert!(!assembly.contains(STUDIO), "{script} must exclude Studio");
        let copies: Vec<_> = assembly
            .lines()
            .map(str::trim)
            .filter(|line| {
                !line.starts_with('#')
                    && line.contains("target/release")
                    && !line.contains("visualizer/target/release")
            })
            .collect();
        assert_eq!(copies.len(), count, "check the release sources in {script}");
        for line in copies {
            assert!(
                line.starts_with(source),
                "unexpected binary in {script}: {line}"
            );
        }
    }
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

    let members = root_packages(&["--workspace"]);
    assert!(
        members.iter().any(|member| member == V1_APPLICATION),
        "the workspace member list must include `{V1_APPLICATION}`: {members:?}"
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
            let approved = (member == V1_APPLICATION && selects(MIXED_APP_FEATURE_NAME))
                || (member == PROJECT_CONFORMANCE_CONSUMER
                    && selects(PROJECT_MIXED_CONFORMANCE_FEATURE))
                || (member == V1_IMPORT_CONSUMER && selects(PROJECT_MIXED_CONFORMANCE_FEATURE));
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

/// Inventory line-leading literal path attributes by filename across every crate.
/// Same-folder, parent-relative and cross-crate spellings all retain the filename.
/// This is not a Rust resolver: cfg_attr, escaped filenames, non-line-leading
/// attributes, macros, implicit module lookup and re-exports are outside it.
fn names_line_leading_helper_path(body: &str, filename: &str) -> bool {
    body.lines().any(|line| {
        line.trim()
            .strip_prefix("#[path")
            .and_then(|attribute| attribute.split_once('"'))
            .and_then(|(_, quoted)| quoted.split_once('"'))
            .is_some_and(|(target, _)| {
                Path::new(target)
                    .file_name()
                    .is_some_and(|name| name == filename)
            })
    })
}

fn line_leading_helper_callers(filename: &str) -> Vec<PathBuf> {
    let root = repo_root();
    let mut callers: Vec<_> = rust_sources(&root.join("crates"))
        .into_iter()
        .filter(|source| names_line_leading_helper_path(&read(source), filename))
        .map(|source| source.strip_prefix(&root).unwrap().to_path_buf())
        .collect();
    callers.sort();
    callers
}

#[test]
fn helper_path_inventory_catches_same_folder_parent_and_cross_crate_spellings() {
    for source in [
        r#"#[path = "helper.rs"] mod helper;"#,
        r#"  #[path = "../helper.rs"]"#,
        r#"#[path = "support/helper.rs"]"#,
        r#"#[path = "../../other_crate/tests/support/helper.rs"]"#,
        r#"#[path = "/workspace/crates/other/tests/support/helper.rs"]"#,
    ] {
        assert!(
            names_line_leading_helper_path(source, "helper.rs"),
            "{source}"
        );
        assert!(!names_line_leading_helper_path(source, "different.rs"));
    }
    assert!(!names_line_leading_helper_path("// helper.rs", "helper.rs"));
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

    // ADR-0104 governs this dependency surface: `synth_core_v2` is the shared
    // V2 unit layer, `synth_script_v2` is the V2 YAMS compiler and bytecode VM,
    // and `thiserror` is the repository's mandated error-derive crate. Zero V1
    // crates and no GUI, MCP, OSC, CPAL, filesystem, or project-loading
    // dependency may appear here.
    let allowed = ["synth_core_v2", "synth_script_v2", "thiserror"];
    for name in &dependencies {
        assert!(
            allowed.contains(&name.as_str()),
            "`{name}` is not on this crate's dependency allowlist; widening the surface is a \
             deliberate change to ADR-0104, not a manifest edit"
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
        "synth_core",
        "synth_dsp",
        "synth_modules",
        "synth_script",
        "synth_engine",
        "synth_mcp",
        "synth_osc",
        "synth_sequencer",
        "pertylizer",
    ] {
        assert!(
            !dependencies.iter().any(|name| name == forbidden),
            "the experimental crate must not depend on {forbidden}: ADR-0104 excludes V1 DSP \
             and module crates and the renderer cannot query a device, a protocol, a project, \
             or a file"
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

#[test]
fn the_workspace_lists_synth_core_v2_as_a_member() {
    let workspace = read(&repo_root().join("Cargo.toml"));
    assert!(
        workspace.contains("\"crates/synth_core_v2\""),
        "the workspace must list `synth_core_v2`, or `cargo test --workspace` skips it entirely"
    );
}

#[test]
fn the_workspace_lists_synth_script_v2_as_a_member() {
    let workspace = read(&repo_root().join("Cargo.toml"));
    assert!(
        workspace.contains("\"crates/synth_script_v2\""),
        "the workspace must list `synth_script_v2`, or `cargo test --workspace` skips it entirely"
    );
}

#[test]
fn synth_script_v2_reaches_only_v2_core_thiserror_and_libm() {
    let crate_root = repo_root().join("crates/synth_script_v2");
    let manifest_path = crate_root.join("Cargo.toml");
    let manifest = read(&manifest_path);
    assert_eq!(
        dependency_names(&manifest),
        vec![
            "libm".to_owned(),
            "thiserror".to_owned(),
            "synth_core_v2".to_owned(),
        ],
        "ADR-0104 admits only `synth_core_v2`, `thiserror`, and `libm` as normal dependencies of synth_script_v2"
    );
    assert!(
        !manifest.contains("[build-dependencies]"),
        "synth_script_v2 must not declare build dependencies"
    );
    assert!(
        !manifest.contains("[dev-dependencies]"),
        "synth_script_v2 has no dev dependencies"
    );
    assert!(
        read(&crate_root.join("src/lib.rs")).contains("#![forbid(unsafe_code)]"),
        "synth_script_v2 must forbid unsafe code"
    );

    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let direct_output = std::process::Command::new(cargo)
        .args(["tree", "--locked", "--manifest-path"])
        .arg(&manifest_path)
        .args([
            "--edges",
            "normal,build",
            "--all-features",
            "--target",
            "all",
            "--depth",
            "1",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--color",
            "never",
        ])
        .current_dir(repo_root())
        .output()
        .expect("cargo tree resolves synth_script_v2 direct dependencies");
    assert!(
        direct_output.status.success(),
        "{}",
        String::from_utf8_lossy(&direct_output.stderr)
    );
    let direct_names: std::collections::BTreeSet<String> = String::from_utf8(direct_output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
        .collect();
    assert_eq!(
        direct_names,
        std::collections::BTreeSet::from([
            "libm".to_owned(),
            "synth_core_v2".to_owned(),
            "synth_script_v2".to_owned(),
            "thiserror".to_owned(),
        ]),
        "synth_script_v2 may have only `synth_core_v2`, `thiserror`, and `libm` as direct normal or build dependencies"
    );

    let graph = serialization_graph(&manifest_path, "normal,build", false);
    let names: std::collections::BTreeSet<_> =
        graph.iter().map(|(name, _)| name.as_str()).collect();
    for expected in ["synth_script_v2", "synth_core_v2", "thiserror", "libm"] {
        assert!(
            names.contains(expected),
            "missing positive dependency control `{expected}` in synth_script_v2 closure: {graph:?}"
        );
    }
    for forbidden in [
        "synth_core",
        "synth_config",
        "synth_dsp",
        "synth_sequencer",
        "synth_modules",
        "synth_script",
        "synth_sampler",
        "synth_engine",
        "synth_mcp",
        "synth_osc",
        "synth_osc_protocol",
        "pertylizer",
        "synth_engine_v2",
        "synth_project_v2",
        "synth_v1_import",
        "serde",
        "serde_json",
        "schemars",
        "strum",
        "cpal",
        "egui",
        "eframe",
    ] {
        assert!(
            !names.contains(forbidden),
            "synth_script_v2 must not reach `{forbidden}` (ADR-0104): {graph:?}"
        );
    }
}

#[test]
fn the_workspace_lists_synth_v1_import_as_a_member_and_v2_crates_do_not_depend_on_it() {
    let workspace = read(&repo_root().join("Cargo.toml"));
    assert!(
        workspace.contains("\"crates/synth_v1_import\""),
        "the workspace must list `synth_v1_import`, or `cargo test --workspace` skips it entirely"
    );
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    for v2_crate in [
        "synth_core_v2",
        "synth_script_v2",
        "synth_engine_v2",
        "synth_project_v2",
    ] {
        let output = std::process::Command::new(&cargo)
            .args([
                "tree",
                "--locked",
                "--package",
                v2_crate,
                "--edges",
                "normal,build,dev",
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
            .expect("cargo tree resolves V2 crate edges");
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
        assert!(
            !names.contains("synth_v1_import"),
            "V2 crate `{v2_crate}` must not depend on `synth_v1_import` (ADR-0104): {tree}"
        );
    }
}

/// The twelve V1/non-V2 workspace crates excluded from V2 normal/build
/// closures under ADR-0104.
const V1_WORKSPACE_CRATES: [&str; 12] = [
    "synth_core",
    "synth_config",
    "synth_dsp",
    "synth_sequencer",
    "synth_modules",
    "synth_script",
    "synth_sampler",
    "synth_engine",
    "synth_mcp",
    "synth_osc",
    "synth_osc_protocol",
    "pertylizer",
];

fn is_rust_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_toml_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

fn contains_ident_with(text: &str, ident: &str, is_ident: fn(u8) -> bool) -> bool {
    let bytes = text.as_bytes();
    let mut offset = 0;
    while let Some(pos) = text[offset..].find(ident) {
        let start = offset + pos;
        let end = start + ident.len();
        let before_ok = start == 0 || !is_ident(bytes[start - 1]);
        let after_ok = end == bytes.len() || !is_ident(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        offset = start + 1;
    }
    false
}

/// True when `text` contains `ident` as a standalone TOML crate identifier
/// (not as a prefix/suffix of a longer name such as `synth_core_v2` or `pertylizer-studio`).
fn contains_crate_ident(text: &str, ident: &str) -> bool {
    contains_ident_with(text, ident, is_toml_ident_byte)
}

/// True when any non-comment Rust code in `source` names `ident` (catching
/// `use <ident> as ...;`, `extern crate <ident>;`, `<ident>::...`, and unspaced
/// operator contexts such as `1-<ident>::...`).
fn code_mentions_crate(source: &str, ident: &str) -> bool {
    source.lines().any(|line| {
        let code = line.split("//").next().unwrap_or("");
        contains_ident_with(code, ident, is_rust_ident_byte)
    })
}

/// Extract the direct `dependencies = [...]` crate names of `package_name` from a
/// Cargo lockfile (`Cargo.lock`).
fn lockfile_direct_dependencies(lockfile: &str, package_name: &str) -> Vec<String> {
    let target = format!(r#"name = "{package_name}""#);
    let mut found_package = false;
    let mut in_deps = false;
    let mut deps = Vec::new();
    for line in lockfile.lines().map(str::trim) {
        if line == "[[package]]" {
            if found_package {
                break;
            }
            continue;
        }
        if !found_package {
            if line == target {
                found_package = true;
            }
            continue;
        }
        if line == "dependencies = [" {
            in_deps = true;
            continue;
        }
        if in_deps {
            if line == "]" {
                break;
            }
            if let Some(quoted) = line.strip_prefix('"').and_then(|s| s.split('"').next())
                && let Some(name) = quoted.split_whitespace().next()
            {
                deps.push(name.to_owned());
            }
        }
    }
    assert!(
        found_package,
        "lockfile did not contain package `{package_name}`"
    );
    deps
}

/// ADR-0104 Stage 0 boundary falsifier: all four V2 crates (`synth_core_v2`,
/// `synth_script_v2`, `synth_engine_v2`, `synth_project_v2`) must have zero
/// normal or build dependency edges to any of the twelve V1 workspace crates or
/// `synth_v1_import`, across all features and all targets. `synth_core_v2`,
/// `synth_script_v2`, and `synth_engine_v2` must also have zero V1 dev-deps;
/// `synth_project_v2`'s dev closure may reach only the two pinned comparison
/// oracles (`synth_core`, `synth_sequencer`); and Studio's manifest and lockfile
/// must declare no direct dependency on any of the twelve V1 workspace crates.
#[test]
fn all_four_v2_crates_exclude_v1_workspace_crates_under_adr_0104() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    for (v2_crate, edges, permitted_dev_oracles) in [
        ("synth_core_v2", "normal,build,dev", &[][..]),
        ("synth_script_v2", "normal,build,dev", &[][..]),
        ("synth_engine_v2", "normal,build,dev", &[][..]),
        ("synth_project_v2", "normal,build", &[][..]),
        (
            "synth_project_v2",
            "normal,build,dev",
            &["synth_core", "synth_sequencer"][..],
        ),
    ] {
        let output = std::process::Command::new(&cargo)
            .args([
                "tree",
                "--locked",
                "--package",
                v2_crate,
                "--edges",
                edges,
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
            .expect("cargo tree resolves V2 crate closure");
        assert!(
            output.status.success(),
            "cargo tree failed for {v2_crate}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let tree = String::from_utf8(output.stdout).unwrap();
        let names: std::collections::BTreeSet<_> = tree
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .collect();
        assert!(
            names.contains(v2_crate),
            "missing positive root control `{v2_crate}`: {tree}"
        );
        for forbidden in V1_WORKSPACE_CRATES
            .into_iter()
            .chain(["synth_v1_import"])
            .filter(|name| !permitted_dev_oracles.contains(name))
        {
            assert!(
                !names.contains(forbidden),
                "V2 crate `{v2_crate}` ({edges}) reaches forbidden crate `{forbidden}` (ADR-0104): {tree}"
            );
        }
    }

    // Fail-closed Studio manifest scan across every non-comment line (covering
    // `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`, target
    // tables, subtables, and renamed aliases) plus direct lockfile edges.
    assert!(
        root_packages(&["--workspace"])
            .iter()
            .any(|name| name == STUDIO)
    );
    let studio_root = repo_root().join("crates").join(STUDIO);
    let studio_manifest = read(&studio_root.join("Cargo.toml"));
    for (line_no, line) in studio_manifest.lines().enumerate() {
        let code = line.split('#').next().unwrap_or("");
        for forbidden in V1_WORKSPACE_CRATES {
            assert!(
                !contains_crate_ident(code, forbidden),
                "Studio Cargo.toml line {} names forbidden direct V1 crate `{forbidden}` (ADR-0104): {line}",
                line_no + 1
            );
        }
    }
    let studio_lock = read(&repo_root().join("Cargo.lock"));
    let studio_direct_deps = lockfile_direct_dependencies(&studio_lock, STUDIO);
    for expected in [
        "synth_core_v2",
        "synth_script_v2",
        "synth_engine_v2",
        "synth_native_files",
        "synth_native_render",
        "synth_project_v2",
        "synth_v1_import",
    ] {
        assert!(
            studio_direct_deps.iter().any(|name| name == expected),
            "Workspace Cargo.lock entry for Studio missing expected direct dependency `{expected}`: {studio_direct_deps:?}"
        );
    }
    for forbidden in V1_WORKSPACE_CRATES {
        assert!(
            !studio_direct_deps.iter().any(|name| name == forbidden),
            "Workspace Cargo.lock entry for Studio has direct V1 dependency `{forbidden}` (ADR-0104): {studio_direct_deps:?}"
        );
    }
}

#[test]
fn synth_core_v2_reaches_only_thiserror_and_stays_v1_and_serde_free() {
    let crate_root = repo_root().join("crates/synth_core_v2");
    let manifest_path = crate_root.join("Cargo.toml");
    let manifest = read(&manifest_path);
    assert_eq!(
        dependency_names(&manifest),
        vec!["thiserror".to_owned()],
        "ADR-0104 Stage 0 Standard 7 admits only `thiserror` as a normal dependency of synth_core_v2"
    );
    assert!(
        !manifest.contains("[build-dependencies]"),
        "synth_core_v2 must not declare build dependencies"
    );
    assert!(
        !manifest.contains("[dev-dependencies]"),
        "synth_core_v2 has no dev dependencies"
    );
    assert!(
        read(&crate_root.join("src/lib.rs")).contains("#![forbid(unsafe_code)]"),
        "synth_core_v2 must forbid unsafe code"
    );

    // Closed-world check on direct normal and build edges across all targets,
    // catching target-specific `[target.'cfg(...)'.dependencies]` or subtables.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let direct_output = std::process::Command::new(cargo)
        .args(["tree", "--locked", "--manifest-path"])
        .arg(&manifest_path)
        .args([
            "--edges",
            "normal,build",
            "--all-features",
            "--target",
            "all",
            "--depth",
            "1",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--color",
            "never",
        ])
        .current_dir(repo_root())
        .output()
        .expect("cargo tree resolves synth_core_v2 direct dependencies");
    assert!(
        direct_output.status.success(),
        "{}",
        String::from_utf8_lossy(&direct_output.stderr)
    );
    let direct_names: std::collections::BTreeSet<String> = String::from_utf8(direct_output.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.split_whitespace().next().map(str::to_owned))
        .collect();
    assert_eq!(
        direct_names,
        std::collections::BTreeSet::from(["synth_core_v2".to_owned(), "thiserror".to_owned()]),
        "synth_core_v2 may have only `thiserror` as a direct normal or build dependency"
    );

    let graph = serialization_graph(&manifest_path, "normal,build", false);
    let names: std::collections::BTreeSet<_> =
        graph.iter().map(|(name, _)| name.as_str()).collect();
    for expected in ["synth_core_v2", "thiserror"] {
        assert!(
            names.contains(expected),
            "missing positive dependency control `{expected}` in synth_core_v2 closure: {graph:?}"
        );
    }
    for forbidden in [
        "synth_core",
        "synth_config",
        "synth_dsp",
        "synth_sequencer",
        "synth_modules",
        "synth_script",
        "synth_sampler",
        "synth_engine",
        "synth_mcp",
        "synth_osc",
        "synth_osc_protocol",
        "pertylizer",
        "synth_engine_v2",
        "synth_project_v2",
        "serde",
        "serde_json",
        "schemars",
        "strum",
        "libm",
        "cpal",
        "egui",
        "eframe",
    ] {
        assert!(
            !names.contains(forbidden),
            "synth_core_v2 must not reach `{forbidden}` (ADR-0104): {graph:?}"
        );
    }
}

/// Named V1 test oracle only: resolved normal/build edges and direct source
/// spellings are checked separately. This does not prove indirect test-module
/// reachability or make the harness a shipping V1 dependency.
#[test]
fn project_legacy_oracle_is_dev_only_and_named_by_conformance_tests() {
    const SEQUENCER_DECLARATION: &str = r#"synth_sequencer = { path = "../synth_sequencer" }"#;
    const CORE_DECLARATION: &str = r#"synth_core = { path = "../synth_core" }"#;
    let consumer = repo_root().join("crates/synth_project_v2");
    let manifest = read(&consumer.join("Cargo.toml"));
    assert_eq!(
        manifest.matches("synth_sequencer").count(),
        2,
        "one exact key/path declaration only"
    );
    let mut section = "";
    let mut sequencer_declarations = 0;
    let mut core_declarations = 0;
    let mut non_v2_core_lines = 0;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
        }
        if line == SEQUENCER_DECLARATION {
            assert_eq!(section, "[dev-dependencies]");
            sequencer_declarations += 1;
        }
        if line == CORE_DECLARATION {
            assert_eq!(section, "[dev-dependencies]");
            core_declarations += 1;
        }
        if !line.starts_with('#') && line.replace("synth_core_v2", "").contains("synth_core") {
            assert_eq!(
                line, CORE_DECLARATION,
                "only one exact dev-dependency declaration for V1 synth_core is permitted: {line}"
            );
            non_v2_core_lines += 1;
        }
    }
    assert_eq!(sequencer_declarations, 1);
    assert_eq!(core_declarations, 1);
    assert_eq!(non_v2_core_lines, 1);
    let mut named_sequencer: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| read(path).contains("synth_sequencer"))
        .map(|path| {
            path.strip_prefix(&consumer)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    named_sequencer.sort();
    assert_eq!(
        named_sequencer,
        ["tests/delay_semantic_audit.rs", "tests/mod_midi_request.rs"]
    );
    // Self-check identifier boundary matching so alias/re-export forms cannot slip past.
    assert!(code_mentions_crate("use synth_core as v1;", "synth_core"));
    assert!(code_mentions_crate(
        "extern crate synth_core;",
        "synth_core"
    ));
    assert!(code_mentions_crate("1-synth_core::FOO", "synth_core"));
    assert!(!code_mentions_crate(
        "use synth_core_v2::Hertz;",
        "synth_core"
    ));
    assert!(!contains_crate_ident(
        r#"name = "pertylizer-studio""#,
        "pertylizer"
    ));
    let mut named_core: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| code_mentions_crate(&read(path), "synth_core"))
        .map(|path| {
            path.strip_prefix(&consumer)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    named_core.sort();
    assert_eq!(named_core, ["tests/delay_semantic_audit.rs"]);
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
    for required in ["synth_project_v2", "synth_core_v2", "synth_script_v2"] {
        assert!(
            names.contains(required),
            "resolved dependency tree omitted {required}: {tree}"
        );
    }
    for forbidden in [
        "synth_core",
        "synth_sequencer",
        "synth_modules",
        "synth_dsp",
        "synth_sampler",
        "synth_engine",
        "synth_script",
        "synth_v1_import",
    ] {
        assert!(
            !names.contains(forbidden),
            "V1 package {forbidden} reaches normal authoring through a feature, target or build edge: {tree}"
        );
    }
}

#[test]
fn project_has_no_v1_engine_edge() {
    let consumer = repo_root().join("crates/synth_project_v2");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = std::process::Command::new(cargo)
        .args([
            "tree",
            "--locked",
            "--package",
            "synth_project_v2",
            "--edges",
            "normal,build,dev",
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
        .expect("cargo tree resolves synth_project_v2 edges");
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
    assert!(
        names.contains("synth_project_v2"),
        "missing positive root control: {tree}"
    );
    assert!(
        !names.contains("synth_engine"),
        "synth_project_v2 must no longer depend on V1 synth_engine: {tree}"
    );
    let named: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| read(path).contains("synth_engine::"))
        .map(|path| path.strip_prefix(&consumer).unwrap().to_path_buf())
        .collect();
    assert!(
        named.is_empty(),
        "synth_project_v2 sources must not name V1 synth_engine: {named:?}"
    );
}

#[test]
fn project_native_value_oracle_is_test_only_and_named_by_conformance_consumers() {
    let consumer = repo_root().join("crates/synth_project_v2");
    let manifest = read(&consumer.join("Cargo.toml"));
    assert!(
        !manifest.contains("synth_modules"),
        "synth_project_v2 must no longer declare synth_modules (ADR-0104)"
    );
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = std::process::Command::new(cargo)
        .args([
            "tree",
            "--locked",
            "--package",
            "synth_project_v2",
            "--edges",
            "normal,build,dev",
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
        .expect("cargo tree resolves synth_project_v2 edges");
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
    assert!(
        names.contains("synth_project_v2"),
        "missing positive root control: {tree}"
    );
    assert!(
        !names.contains("synth_modules"),
        "synth_project_v2 must no longer reach synth_modules on any edge: {tree}"
    );
    let named: Vec<_> = rust_sources(&consumer)
        .into_iter()
        .filter(|path| read(path).contains("synth_modules"))
        .map(|path| {
            path.strip_prefix(&consumer)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/")
        })
        .collect();
    assert!(
        named.is_empty(),
        "synth_project_v2 sources must not name synth_modules: {named:?}"
    );
    let import_crate = repo_root().join("crates/synth_v1_import");
    let mut constructor_includes: Vec<_> = rust_sources(&import_crate)
        .into_iter()
        .filter(|path| read(path).contains("support/legacy_module_oracle.rs"))
        .map(|path| path.strip_prefix(&import_crate).unwrap().to_path_buf())
        .collect();
    constructor_includes.sort();
    assert_eq!(
        constructor_includes,
        [
            std::path::PathBuf::from("tests/legacy_catalogue.rs"),
            std::path::PathBuf::from("tests/native_parameter_values.rs"),
        ]
    );
    let matrix_includes: Vec<_> = rust_sources(&import_crate)
        .into_iter()
        .filter(|path| read(path).contains("support/owned_patch_matrix_contract.rs"))
        .map(|path| path.strip_prefix(&import_crate).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        matrix_includes,
        [std::path::PathBuf::from(
            "src/authoring/saved_parameters/matrix.rs"
        )]
    );
    assert!(read(&import_crate.join("src/authoring/saved_parameters/matrix.rs"))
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
fn application_canonical_project_consumer_has_one_normal_edge_and_no_build_edge() {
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
            assert_eq!(section, "[dependencies]");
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
            "src/bin/gen_schemas.rs",
            "src/lowering/tests/evd_0025.rs",
            "tests/native_archive.rs",
            "tests/native_builtin_projects.rs",
            "tests/native_project_parameters.rs",
            "tests/support/application_operation_adapters.rs",
            "tests/support/application_v2_coexistence.rs",
            "tests/support/best_effort_corpus.rs",
            "tests/support/best_effort_graph_parts.rs",
            "tests/support/best_effort_project.rs",
            "tests/support/best_effort_sample_library.rs",
            "tests/support/best_effort_sampler.rs",
            "tests/support/canonical_save.rs",
            "tests/support/fresh_legacy_open.rs",
            "tests/support/legacy_editor_groups.rs",
            "tests/support/mod_grid_reference_import.rs",
            "tests/support/mod_grid_sampler_import.rs",
            "tests/support/native_builtin_oracle.rs",
        ]
    );
    let library = repo_root().join("crates/synth_native_files");
    assert!(read(&library.join("src/lib.rs")).contains("#[cfg(test)]\nmod native_test_support;"));
    assert!(read(&library.join("src/io.rs")).contains(
        "#[cfg(all(\n    target_os = \"linux\",\n    any(target_arch = \"x86_64\", target_arch = \"aarch64\")\n))]\npub(crate) mod native_recovery;"
    ));
    assert_eq!(
        line_leading_helper_callers("native_builtin_oracle.rs"),
        [std::path::PathBuf::from(
            "crates/pertylizer/tests/native_builtin_projects.rs"
        )]
    );
    assert_eq!(
        line_leading_helper_callers("captured_builtin_conversion.rs"),
        [std::path::PathBuf::from(
            "crates/pertylizer/tests/native_builtin_projects.rs"
        )]
    );
    assert_eq!(
        line_leading_helper_callers("best_effort_corpus.rs"),
        [std::path::PathBuf::from(
            "crates/pertylizer/tests/native_project_parameters.rs"
        )]
    );
    let graph_oracle_includes: Vec<_> = rust_sources(&application)
        .into_iter()
        .filter(|path| read(path).contains("support/best_effort_graph_parts.rs"))
        .map(|path| path.strip_prefix(&application).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        graph_oracle_includes,
        [std::path::PathBuf::from(
            "tests/native_project_parameters.rs"
        )]
    );
    let project_oracle_includes: Vec<_> = rust_sources(&application)
        .into_iter()
        .filter(|path| read(path).contains("support/best_effort_project.rs"))
        .map(|path| path.strip_prefix(&application).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        project_oracle_includes,
        [std::path::PathBuf::from(
            "tests/native_project_parameters.rs"
        )]
    );
    let sample_oracle_includes: Vec<_> = rust_sources(&application)
        .into_iter()
        .filter(|path| read(path).contains("support/best_effort_sample_library.rs"))
        .map(|path| path.strip_prefix(&application).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        sample_oracle_includes,
        [std::path::PathBuf::from(
            "tests/native_project_parameters.rs"
        )]
    );
    let sampler_oracle_includes: Vec<_> = rust_sources(&application)
        .into_iter()
        .filter(|path| read(path).contains("support/best_effort_sampler.rs"))
        .map(|path| path.strip_prefix(&application).unwrap().to_path_buf())
        .collect();
    assert_eq!(
        sampler_oracle_includes,
        [std::path::PathBuf::from(
            "tests/native_project_parameters.rs"
        )]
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
    let consumers = [
        V1_APPLICATION,
        STUDIO,
        "synth_native_files",
        "synth_native_render",
        V1_IMPORT_CONSUMER,
    ]
    .map(str::to_owned)
    .into_iter()
    .collect();
    assert_eq!(
        dependents("normal"),
        consumers,
        "unexpected project consumer"
    );
    assert!(dependents("build").is_empty());
    assert_eq!(
        dependents("normal,build,dev"),
        consumers,
        "unexpected project test consumer"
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
        "synth_core_v2",
        "synth_script_v2",
        "serde_json",
    ] {
        assert!(
            names.contains(expected),
            "missing positive dependency control {expected}: {packages:?}"
        );
    }
    for forbidden in V1_WORKSPACE_CRATES.into_iter().chain([
        "synth_v1_import",
        "synth_engine_v2",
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
    ]) {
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
    check_consumer_format(&root, &fixture);
    let stdout = run_normal_consumer(&root, &fixture, "project-serialization-probe", "", None);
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
        "tagged_tuning::tagged_tuning_round_trips_the_complete_native_document_under_json_feature_unions",
        "tagged_tuning::tagged_cents_leaf_retains_signed_zero_and_refuses_synthetic_number_objects",
        "asset_boundaries::second_zone_preserves_instruments_and_editor_metadata",
        "asset_boundaries::overlapping_zone_order_is_authored_and_not_identity_order",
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
        "synth_core_v2",
        "egui",
    ] {
        assert!(
            names.contains(expected),
            "GUI witness lacks its actual normal dependency {expected}"
        );
    }
    for forbidden in V1_WORKSPACE_CRATES.into_iter().chain([
        "synth_v1_import",
        "synth_engine_v2",
        "eframe",
        "winit",
        "cpal",
        "alsa",
        "alsa-sys",
        "jack",
        "jack-sys",
        "midir",
    ]) {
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
    check_consumer_format(&root, &fixture);
    let stdout = run_normal_consumer(&root, &fixture, "sample-map-editor-probe", "", None);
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

#[test]
#[ignore = "slow 8-way serde_json feature-union matrix (see docs/workflow/gates.md for when to run -- --ignored)"]
fn project_tagged_tuning_reader_survives_json_feature_unions() {
    let root = repo_root();
    let fixture =
        root.join("crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml");
    check_consumer_format(&root, &fixture);
    let mut baseline = None;
    for features in [
        "",
        "preserve-order",
        "arbitrary-precision",
        "preserve-order,arbitrary-precision",
        "float-roundtrip",
        "float-roundtrip,arbitrary-precision",
        "preserve-order,float-roundtrip",
        "preserve-order,float-roundtrip,arbitrary-precision",
    ] {
        let stdout = run_normal_consumer(
            &root,
            &fixture,
            "project-tuning-feature-probe",
            features,
            Some("tagged_tuning::"),
        );
        for name in [
            "tagged_tuning_round_trips_the_complete_native_document_under_json_feature_unions",
            "tagged_cents_leaf_retains_signed_zero_and_refuses_synthetic_number_objects",
        ] {
            assert!(
                stdout.contains(&format!("test tagged_tuning::{name} ...")),
                "{features}: {stdout}"
            );
        }
        // With one test thread, nocapture prints the digest between the test
        // name and its final ok. Check the successful summary independently.
        assert!(
            stdout.contains("test result: ok. 2 passed; 0 failed"),
            "{features}: {stdout}"
        );
        run_legacy_conversion_feature_controls(&root, features);
        let digest = stdout
            .lines()
            .find_map(|line| {
                line.find("TAGGED_TUNING_DIGEST ")
                    .map(|start| &line[start..])
            })
            .expect("semantic digest witness executes");
        if let Some(expected) = &baseline {
            assert_eq!(digest, expected, "{features}");
        } else {
            baseline = Some(digest.to_owned());
        }
    }
}

// Select only these integration targets: the model's dev Core dependency is a
// library here, so it cannot recursively run this boundary suite. Keep a separate
// artifact directory from the parent Cargo process, reusing the feature probes.
fn run_legacy_conversion_feature_controls(root: &Path, features: &str) {
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let target = if target.is_absolute() {
        target
    } else {
        root.join(target)
    }
    .join("project-tuning-feature-probe");
    let selected = features
        .split(',')
        .filter(|name| !name.is_empty())
        .map(|name| match name {
            "preserve-order" => "serde_json/preserve_order",
            "arbitrary-precision" => "serde_json/arbitrary_precision",
            "float-roundtrip" => "serde_json/float_roundtrip",
            other => panic!("unknown feature control {other}"),
        })
        .collect::<Vec<_>>()
        .join(",");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let controls = [
        (
            "legacy_parameters",
            &[
                "source_numeric_stages_preserve_declared_meanings_under_json_feature_unions",
                "effective_state_keeps_atomicity_fanout_and_lossless_ignored_identities",
            ][..],
            "test result: ok. 2 passed; 0 failed; 0 ignored",
        ),
        (
            "legacy_catalogue",
            &[
                "frozen_data_matches_actual_constructors_descriptors_and_source_hashes",
                "constructors_are_fresh_after_an_instance_is_edited",
                "effective_setter_state_matches_actual_v1_after_every_assignment",
                "refused_assignments_preserve_the_entire_effective_state",
                "overflow_rounding_foreign_ids_and_alias_reports_follow_source_laws",
            ][..],
            "test result: ok. 5 passed; 0 failed; 1 ignored",
        ),
        (
            "sample_library",
            &[
                "unreferenced_waves_allocate_in_numeric_order_and_equal_pcm_keeps_entities",
                "aliases_are_all_omitted_without_decode_or_allocation",
                "truncated_huge_data_does_not_consume_pcm_grant_in_either_order",
                "nonfinite_decode_consumes_grant_but_header_rejections_do_not",
                "oversized_garbage_and_valid_entity_overflow_abort_the_stage",
                "valid_table_ignores_shape_and_bounds_regions_preserving_crossfade",
                "rejected_v1_table_salvages_selected_leaves_and_shadowed_rows_have_no_projection",
                "missing_metadata_uses_constructor_trace_and_changed_candidate_poisoning_is_atomic",
                "malformed_containers_missing_assets_and_exact_row_limit_remain_explicit",
                "integer_field_types_and_empty_region_fallback_do_not_invent_coordinates",
                "padded_pcm24_and_multichannel_storage_use_physical_container_width",
                "metadata_struct_sequences_preserve_values_and_positional_source_coordinates",
                "unsupported_container_width_and_entity_limit_precede_decode_work",
                "metadata_record_provenance_never_promotes_constructor_anchors_to_source_owners",
            ][..],
            "test result: ok. 14 passed; 0 failed; 0 ignored",
        ),
        (
            "conversion_report_v4",
            &[
                "version_four_wire_shape_missing_repair_and_exact_budget_are_pinned",
                "every_older_profile_refuses_each_new_tag_and_poisoning_is_preserved",
                "repair_cannot_fabricate_missing_parents_or_ignore_absent_values",
                "structural_repair_never_turns_a_missing_archive_member_into_input",
            ][..],
            "test result: ok. 4 passed; 0 failed; 0 ignored",
        ),
        (
            "decoded_sample_report",
            &[
                "unreferenced_metadata_free_wave_has_a_checked_pcm_witness_without_native_pins",
                "aliases_and_source_or_native_identity_merges_refuse_before_decoded_rows",
                "equal_pcm_sources_keep_distinct_sample_entities_and_clones_cannot_retarget",
                "missing_pairs_conflicting_disclaimers_and_whole_blob_omissions_refuse",
                "byte_key_capture_namespace_and_sample_membership_mismatches_refuse",
                "decoded_native_and_wire_budgets_are_exact_and_maps_bind_only_once",
                "old_profiles_reject_mapping_and_prepared_decode_emission",
                "frozen_decoder_law_pins_pcm_edges_signed_zero_and_parser_version",
                "native_source_origin_and_retained_original_bytes_are_checked",
            ][..],
            "test result: ok. 9 passed; 0 failed; 0 ignored",
        ),
        (
            "conversion_report_v3",
            &[
                "version_three_exact_wire_budget_and_original_member_payloads_are_pinned",
                "logical_script_parameters_resolve_each_owner_and_preserve_sparse_absence",
                "structural_paths_cannot_attribute_script_state_or_any_containing_subtree",
                "source_mismatch_blob_exactness_and_capability_retargeting_poison_completion",
                "evidence_failure_and_logical_capture_budget_are_fail_closed",
                "older_report_profiles_refuse_new_coordinates_and_destinations",
                "missing_members_have_explicit_presence_and_never_claim_transferred_values",
                "streamed_inventory_escaping_and_failed_evidence_count_against_exact_budgets",
            ][..],
            "test result: ok. 8 passed; 0 failed; 0 ignored",
        ),
        (
            "source_capture",
            &[
                "json_leaf_inventory_preserves_empty_containers_escaped_paths_and_raw_numbers",
                "complete_inventory_retains_exact_bytes_original_ordinals_and_independent_digests",
                "unsafe_duplicate_reserved_and_nonempty_directory_inputs_refuse",
                "cumulative_payload_name_and_json_indexes_include_primary_and_poison_on_exhaustion",
                "supporting_json_is_layout_selected_and_never_silently_reclassified",
                "issued_coordinates_preserve_capture_identity_and_only_justify_real_absence",
                "incomplete_or_aborted_inventory_never_becomes_a_completed_capture",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "standalone_conversion_source",
            &[
                "exact_standalone_text_and_coordinates_have_no_project_envelope_or_defaults",
                "explicit_standalone_entry_refuses_project_native_markers_and_nonobjects",
                "standalone_indexing_enforces_original_bytes_values_and_pointer_limits",
                "project_census_and_project_reports_refuse_standalone_sources",
            ][..],
            "test result: ok. 4 passed; 0 failed; 0 ignored",
        ),
        (
            "standalone_conversion_report",
            &[
                "reports_bind_actual_package_kind_body_and_digest_without_project_source_claims",
                "wrong_source_kind_project_context_bare_patch_and_changed_candidate_refuse",
                "package_field_quota_refusals_poison_completion",
                "actual_body_capture_and_complete_report_bytes_have_exact_boundaries",
                "logical_script_values_are_available_but_structural_state_capture_is_refused",
                "a_project_resource_capture_cannot_certify_standalone_assets",
                "standalone_json_presence_rules_match_project_v5_including_repairs_and_absences",
                "repeated_unqualified_rows_match_v5_source_binding_and_idempotence",
                "shared_graph_trace_emits_against_real_instrument_package_paths",
                "standalone_metadata_transfers_repairs_and_reports_actual_preset_fields",
                "standalone_metadata_rejects_wrong_roots_tag_overflow_and_mismatched_results",
                "standalone_settings_preserve_source_order_and_ignore_global_snapshots",
                "standalone_settings_defaults_limits_and_foreign_sources_are_explicit",
                "standalone_outputs_project_source_selection_into_actual_preset_graph",
                "standalone_output_receipts_reject_foreign_sources_and_changed_destinations",
                "standalone_preset_constructor_retains_groups_settings_and_canonical_package",
                "standalone_preset_namespace_determinism_and_named_refusals",
                "standalone_settings_report_failures_poison_completion",
                "standalone_output_surface_guards_and_stereo_capabilities_are_source_bound",
                "standalone_group_receipts_verify_actual_layout_graph_owner_and_source",
                "unhosted_graph_is_single_from_staging_and_reports_actual_template_fields",
                "unhosted_script_and_matrix_bindings_preserve_source_roles_inside_one_graph",
                "standalone_template_constructor_preserves_metadata_geometry_and_local_interfaces",
                "standalone_template_namespaces_refusals_and_limits_do_not_create_empty_packages",
                "template_metadata_receipts_bind_both_destinations_and_reject_foreign_sources",
                "template_metadata_repairs_are_native_repairs_not_source_defaults",
                "unhosted_effect_interfaces_are_refused_even_when_descriptors_have_ports",
            ][..],
            "test result: ok. 27 passed; 0 failed; 0 ignored",
        ),
        (
            "conversion_report",
            &[
                "source_index_retains_exact_lexemes_decoded_keys_and_null_presence",
                "source_budgets_and_versions_refuse_before_a_report_exists",
                "byte_ingress_preserves_payload_and_refuses_text_repair_before_indexing",
                "reports_bind_source_and_native_fields_without_owning_native_state",
                "any_failed_record_poisoning_prevents_truncated_completion",
                "encoded_budget_counts_escaping_and_numbers_never_turn_into_null",
                "invalid_paths_policies_and_destinations_poison_report_completion",
                "report_export_version_one_wire_shape_is_pinned",
            ][..],
            "test result: ok. 8 passed; 0 failed; 0 ignored",
        ),
        (
            "native_conversion_values",
            &[
                "every_frozen_constructor_is_a_valid_native_seed",
                "every_constructor_address_handles_extreme_typed_requests",
                "native_representable_requests_survive_source_setter_clamps",
                "invalid_leaves_use_setter_then_declared_constructor_default",
                "delay_alias_and_mseg_fixed_slot_addresses_keep_every_target",
                "nonfinite_values_and_native_zero_canonicalization_are_explicit",
                "foreign_sample_identity_is_ignored_and_wrong_kind_poisons_completion",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "native_source_values",
            &[
                "native_domains_keep_source_scalars_before_v1_type_clamps",
                "unrepresentable_raw_values_use_the_complete_v1_law",
                "source_representations_and_unknown_choices_are_explicit",
                "source_overflow_and_negative_zero_retain_their_evidence",
                "integer_source_values_are_checked_before_v1_rounding",
                "interpreted_alias_slots_and_default_read_back_from_native_fields",
                "integer_negative_zero_is_explicit_canonicalization",
                "source_provenance_poisoning_and_ignored_identity_keep_original_data",
                "observation_requests_defaults_and_nonfinite_source_state_remain_explicit",
            ][..],
            "test result: ok. 9 passed; 0 failed; 0 ignored",
        ),
        (
            "project_records",
            &[
                "object_and_sequence_keep_exact_paths_lexemes_absence_and_unknown_values",
                "limits_include_unknown_fields_and_missing_or_scalar_records_do_not_default",
                "automation_records_keep_point_order_raw_values_and_positional_absence",
                "raw_automation_limits_charge_invalid_targets_and_points_before_filtering_atomically",
                "raw_automation_distinguishes_missing_invalid_empty_and_positional_containers",
                "automation_point_collisions_have_no_winner_and_decreases_empty_only_the_points",
                "automation_point_width_saturation_zero_and_curve_repairs_have_explicit_dispositions",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "sidechain",
            &[
                "stable_zero_target_uses_retained_channel_pre_fader_and_reports_timing",
                "missing_null_bad_undeclared_ambiguous_and_omitted_targets_are_distinct",
                "positional_self_and_cyclic_references_keep_authoring_intent",
                "construction_rejects_duplicate_wrong_owner_stale_batch_and_record_limits",
                "final_report_rechecks_source_retained_set_target_roles_value_and_budget",
            ][..],
            "test result: ok. 5 passed; 0 failed; 0 ignored",
        ),
        (
            "patch_settings",
            &[
                "requested_effects_precede_unmentioned_source_order_even_after_native_reordering",
                "order_aliases_duplicates_bad_roles_and_omitted_declarations_have_explicit_dispositions",
                "absent_empty_and_malformed_settings_default_at_real_source_coordinates",
                "limits_and_original_allocation_authority_precede_filtering_and_publish_nothing",
                "binding_and_apply_preflight_refuse_foreign_source_changed_graphs_and_wrong_owners",
                "report_rechecks_complete_order_preview_identity_and_budget_with_poisoned_failure",
            ][..],
            "test result: ok. 6 passed; 0 failed; 0 ignored",
        ),
        (
            "global_effect_chain",
            &[
                "spectral_normalizations_name_the_retained_master_and_return_fields",
                "global_chain_exact_lookup_retains_order_metadata_and_stale_prefix_with_explicit_ignored_parameters",
                "all_canonical_identity_collisions_are_omitted_before_type_or_parameter_filtering",
                "raw_count_and_record_bounds_and_repeated_paths_refuse_before_allocating",
                "final_graph_order_position_capture_and_budget_changes_poison_chain_report_completion",
                "return_chain_bindings_are_graph_scoped_and_final_coordinates_follow_reordered_buses",
                "both_versions_and_record_shapes_distinguish_invalid_types_from_unsupported_effects",
                "ignored_global_parameters_follow_the_actual_untagged_v1_shape_without_native_float_admission",
                "a_wrongly_scoped_chain_layout_is_rejected_before_a_report_can_be_created",
                "active_global_wire_rejection_is_explicit_recovery_without_losing_a_valid_authored_value",
            ][..],
            "test result: ok. 10 passed; 0 failed; 0 ignored",
        ),
        (
            "project_global_effects",
            &[
                "repeated_carriers_append_in_source_order_and_bus_reordering_preserves_report_coordinates",
                "duplicate_module_addresses_across_repeated_carriers_are_all_omitted_without_cross_bus_collisions",
                "missing_empty_invalid_and_positional_carriers_have_explicit_default_and_omission_dispositions",
                "raw_limits_and_foreign_empty_batches_refuse_before_allocating_and_wrong_roles_apply_atomically",
                "final_order_layout_retained_set_capture_budget_and_owner_changes_poison_report_completion",
                "both_versions_with_positional_global_records_keep_fresh_chain_layouts_and_default_unmentioned_returns",
                "repeated_empty_invalid_and_missing_carrier_contributions_never_claim_the_combined_order_is_exact_or_a_native_default",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "project_arrangement",
            &[
                "both_versions_and_record_shapes_keep_second_endpoints_order_multiplicity_and_zero_windows",
                "ambiguous_missing_omitted_and_invalid_endpoints_never_choose_a_replacement",
                "source_defaults_invalid_leaves_and_numeric_steps_preserve_representable_values",
                "overflowing_ends_are_omitted_but_an_explicit_zero_window_at_maximum_start_survives",
                "derived_automation_prefixes_use_final_field_coordinates_and_honest_empty_projection_origins",
                "raw_count_record_limits_and_foreign_or_stale_batches_fail_before_endpoint_filtering",
                "final_values_order_endpoints_source_version_and_budget_changes_poison_completion",
                "omitted_source_ordinals_cannot_be_retyped_as_derived_placement_ids_or_track_roles",
                "referenced_pattern_slots_refuse_unjoined_bindings_but_unplaced_slots_remain_authored",
                "actual_v1_unit_modes_preserve_component_report_parent_only_behavior",
            ][..],
            "test result: ok. 10 passed; 0 failed; 0 ignored",
        ),
        (
            "mod_grid_parameters",
            &[
                "exact_ids_and_numeric_only_requests_preserve_siblings_and_report_native_defaults",
                "direct_numeric_decode_matches_actual_module_node_including_underflow_and_overflow",
                "final_grid_and_node_order_select_snapshot_field_coordinates_without_a_wire_extension",
                "stale_values_wrong_node_role_foreign_capture_and_budget_poison_completion",
                "short_positional_module_records_select_defaults_at_existing_source_anchors",
                "raw_parameter_limits_and_context_errors_refuse_before_lookup_or_native_preparation",
            ][..],
            "test result: ok. 6 passed; 0 failed; 0 ignored",
        ),
        (
            "project_mod_grids",
            &[
                "both_source_versions_keep_five_config_families_numeric_node_order_seed_metadata_and_layouts",
                "source_replay_precedes_native_filtering_and_never_resurrects_shadowed_cables",
                "raw_limits_precede_invalid_owner_filtering_and_pending_profiles_allocate_nothing",
                "changed_graph_layout_source_namespace_and_report_budgets_poison_completion",
                "optional_pools_and_ambiguous_graphs_have_explicit_dispositions_and_omitted_ids_cannot_change_roles",
                "node_pools_above_the_source_editor_cap_are_retained_without_hidden_truncation",
                "signal_monitor_ports_and_unit_variant_map_forms_follow_the_actual_source_decoder",
                "malformed_writers_keep_conservative_history_without_claiming_unrelated_node_repairs",
                "omitted_target_bodies_invalid_metadata_and_variant_records_have_complete_dispositions",
                "audio_taps_keep_master_intent_and_report_unqualified_laws_in_both_versions",
                "invalid_or_unavailable_tap_sources_are_omitted_without_resurrecting_later_writers",
                "fresh_control_scripts_keep_inactive_requests_seed_and_fixed_ports_in_both_versions",
                "inactive_script_invalid_values_preserve_name_reservations_and_sparse_absence",
                "script_state_history_values_program_seed_and_report_budget_cannot_change_after_preparation",
                "sampler_controls::numeric_selection_uses_real_source_cast_and_checked_maps_without_hydration_in_both_versions",
                "sampler_controls::absent_or_invalid_numeric_requests_use_empty_map_but_missing_positive_assets_omit_the_node",
                "sampler_controls::resource_capture_batch_sampling_and_raw_limits_refuse_before_child_allocation",
                "sampler_controls::changed_resources_node_binding_report_version_and_budget_poison_completion",
                "sampler_controls::root_patch_sampler_trace_cannot_bind_a_hosted_grid_definition",
                "sampler_controls::source_metadata_is_preserved_without_inventing_a_grid_hydration_observation",
                "sampler_controls::hosted_grid_trace_cannot_follow_its_sampler_into_a_root_dsp_graph",
                "sampler_controls::an_omitted_sampler_identity_cannot_be_reused_as_a_cheap_grid_node",
                "sampler_controls::omitted_sampler_keeps_matrix_factory_instance_addresses_and_mandatory_resource_evidence",
                "matrix_controls::numeric_source_order_keeps_second_lfo_and_first_filter_without_program_children",
                "matrix_controls::a_factory_in_another_grid_never_fills_an_undeclared_local_matrix_endpoint",
                "matrix_controls::modified_matrix_candidates_old_reports_and_exact_row_budgets_poison_completion",
                "matrix_controls::both_envelope_follower_sources_retain_the_selected_native_signal",
                "matrix_controls::kinetic_position_is_retained_and_unsupported_derivatives_are_reported",
                "unhosted_controls::unhosted_effects_and_visualizers_keep_data_with_exact_and_explicit_catalogue_law_rows",
                "unhosted_controls::unhosted_invalid_and_positional_parameters_use_native_defaults_at_real_source_coordinates",
                "unhosted_controls::final_unhosted_values_and_raw_limits_refuse_without_unexplained_partial_publication",
                "unhosted_controls::unhosted_numeric_width_foreign_batch_and_late_budget_have_explicit_boundaries",
            ][..],
            "test result: ok. 32 passed; 0 failed; 0 ignored",
        ),
        (
            "project_mod_graphs_source",
            &[
                "actual_song_rebuild_replays_cables_in_source_order_and_keeps_the_first_valid_writer",
                "actual_song_rebuild_drops_only_cycle_closing_cables_and_does_not_qualify_port_names",
                "actual_song_rebuild_does_not_apply_the_editor_node_cap_or_clean_graph_assignments",
            ][..],
            "test result: ok. 3 passed; 0 failed; 0 ignored",
        ),
        (
            "project_note_bindings",
            &[
                "actual_note_scope_ornament_controls_preserve_both_authoring_fields_in_both_versions",
                "resolved_empty_and_populated_pools_suppress_but_preserve_the_dormant_rack",
                "genuinely_missing_pattern_graphs_activate_the_rack_without_preserving_dangling_native_ids",
                "declared_omitted_and_ambiguous_graphs_never_activate_a_dormant_rack",
                "unreadable_pools_and_unaddressable_declarations_keep_racks_dormant",
                "raw_graph_rack_and_automation_limits_refuse_before_allocation",
                "final_references_pooled_values_layouts_source_namespace_and_budget_are_sealed",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "project_note_graphs",
            &[
                "all_twelve_node_kinds_keep_actual_v1_defaults_requests_and_scoped_metadata",
                "terminal_selection_matches_actual_v1_longest_chain_and_numeric_source_ties",
                "invalid_leaves_preserve_siblings_full_step_tables_and_explicit_span_repairs",
                "unsupported_nodes_bad_keys_and_conflicting_edges_have_no_identity_winner_or_bridge",
                "source_value_and_gate_inputs_keep_roles_defaults_and_ignored_stream_indices",
                "raw_counts_and_nested_records_refuse_before_invalid_graph_or_node_filtering",
                "cycles_omit_the_graph_and_late_report_paths_follow_retained_native_positions",
                "final_graph_layout_source_namespace_and_diagnostic_budget_changes_poison_completion",
                "absent_empty_invalid_pools_keep_default_origins_when_derived_graphs_coexist",
                "source_sanitization_keeps_last_writers_before_filtering_and_collapses_exact_duplicates",
                "note_palette_presets_match_the_v1_add_menu_and_socket_roles",
            ][..],
            "test result: ok. 11 passed; 0 failed; 0 ignored",
        ),
        (
            "project_racks",
            &[
                "all_four_processor_kinds_preserve_authored_order_defaults_banks_and_seed_in_both_versions",
                "malformed_leaves_keep_valid_siblings_and_wider_native_requests_are_explicit_repairs",
                "unsupported_stages_and_incident_adjacencies_are_omitted_without_a_bridge",
                "racks_longer_than_the_v1_node_cap_are_retained_in_full_within_trusted_limits",
                "raw_rack_payload_and_array_limits_run_before_invalid_parent_or_tag_filtering",
                "rack_report_paths_follow_actual_graph_positions_among_other_pooled_graphs",
                "changed_rack_values_edges_layout_source_namespace_and_budget_poison_report_completion",
                "rack_graph_defaults_and_automation_limits_do_not_consume_ids_on_refusal",
            ][..],
            "test result: ok. 8 passed; 0 failed; 0 ignored",
        ),
        (
            "project_patterns",
            &[
                "both_versions_and_record_shapes_preserve_note_values_tie_order_and_hidden_zero_duration",
                "invalid_leaves_keep_valid_siblings_and_wider_native_requests_have_explicit_wire_repairs",
                "empty_expressions_and_overflowing_optional_structures_emit_only_existing_destinations",
                "colliding_and_invalid_owners_have_no_winner_while_unavailable_notes_get_an_explicit_empty_pool",
                "nested_record_limits_apply_before_parent_and_note_owner_filtering",
                "final_note_order_values_lanes_source_version_and_budget_changes_poison_reports",
                "invalid_automation_lanes_are_omitted_without_fabricated_point_defaults",
                "unique_host_automation_is_inline_relative_and_round_trips_with_final_field_reports",
                "duplicate_host_and_fixed_automation_leave_sealed_separate_plans_in_the_original_batch",
                "raw_automation_bounds_precede_invalid_pattern_filtering_and_native_allocations",
                "inline_automation_final_value_target_and_late_budget_changes_poison_reports",
                "host_target_shapes_unknown_fields_and_omitted_prefixes_keep_final_inline_coordinates",
                "actual_v1_float_underflow_and_saturating_overflow_precede_native_note_selection",
                "reviewed_defaults_and_each_numeric_step_have_distinct_policies_and_exact_transfers",
            ][..],
            "test result: ok. 14 passed; 0 failed; 0 ignored",
        ),
        (
            "project_note_owners",
            &[
                "local_ids_are_scoped_to_patterns_and_reserved_in_the_original_uncommitted_batch",
                "all_colliding_notes_and_parents_remain_visible_without_allocating_a_winner",
                "unavailable_note_pools_are_distinct_from_authored_empty_arrays",
                "raw_limits_apply_before_invalid_parent_or_note_identity_filtering",
                "foreign_source_sibling_batch_and_stale_authority_are_rejected_even_for_empty_pools",
                "note_reservations_are_single_assignment_even_when_no_note_ids_are_minted",
                "unavailable_parent_pattern_pools_remain_distinct_from_undeclared_pattern_ids",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "project_root_composition",
            &[
                "implemented_root_stages_keep_one_original_batch_and_emit_against_one_final_candidate",
                "external_targets::concrete_script_histories_and_resource_scalar_spaces_survive_prefix_mismatches",
                "external_targets::changed_external_script_selectors_and_owners_poison_the_target_report",
                "external_targets::external_target_trace_refuses_old_reports_and_an_exact_late_row_budget",
                "automation_targets::instrument_automation_selects_lowest_existing_source_instance_and_never_promotes_an_omitted_winner",
                "automation_targets::automation_module_selectors_follow_actual_script_histories_and_keep_resource_identities_distinct",
                "automation_targets::automation_target_resolution_rejects_foreign_source_plans_and_foreign_batches_without_allocating",
                "automation_targets::session_dependent_instrument_winners_are_not_guessed_and_signal_monitor_dispatch_is_qualified",
                "automation_targets::retained_instrument_descriptor_mismatches_are_inactive_not_invalid_source_identities",
                "automation_join::extracted_lanes_create_independent_clips_and_copy_source_windows_without_flattening",
                "automation_join::unplaced_fixed_curves_get_generated_zero_occurrences_and_relative_curves_stay_unplaced",
                "automation_join::fixed_occurrences_survive_source_host_collisions_while_absent_hosts_are_explicit",
                "automation_join::derived_limits_and_omitted_lane_ordinal_reuse_refuse_before_allocation",
                "automation_join::joined_reports_reject_changed_values_owners_placements_and_wrong_lineage",
                "composed_root_traces_accept_a_final_join_with_derived_tracks_and_placements",
                "automation_join::occurrence_absence_defaults_and_invalid_clocks_have_explicit_dispositions",
                "automation_join::unreadable_track_pools_and_relative_host_losses_name_the_actual_dependency",
                "complete_conversion::complete_conversion_returns_one_validated_document_assets_and_mandatory_report",
                "complete_conversion::saved_focus_uses_real_zero_and_source_first_fallback_without_native_promotion",
                "complete_conversion::preparation_and_late_report_limits_return_no_validated_conversion_product",
                "complete_conversion::bundled_assets_survive_complete_conversion_and_asset_limits_fail_before_output",
                "complete_conversion::file_root::root_job_converts_its_exact_source_and_namespace_then_stages_without_registering_the_successor",
                "complete_conversion::file_root::foreign_and_cancelled_converted_jobs_refuse_before_instance_mint_and_return_the_job",
                "complete_conversion::file_root::conversion_failure_retains_source_and_reservation_until_explicit_cancel",
                "complete_conversion::file_root::post_mint_staging_refusal_keeps_job_reservation_and_never_registers_the_successor",
                "complete_corpus::bundled_plain_projects_convert_and_round_trip_with_verified_mandatory_reports",
                "complete_conversion::resource_review_metadata_compound_unknown_fields_have_complete_dispositions",
                "complete_conversion::corrupt_and_aliased_waves_dispose_root_and_grid_samplers_through_complete_conversion",
                "complete_conversion::resource_review_mod_grid_compound_sampler_reference_has_complete_dispositions",
                "complete_conversion::resource_review_metadata_omissions_keep_native_values_and_exact_child_originals",
                "complete_conversion::resource_review_invalid_metadata_compounds_and_empty_tables_have_leaf_dispositions",
                "complete_conversion::resource_review_invalid_root_and_grid_sampler_compounds_preserve_fallback_and_originals",
                "complete_conversion::resource_review_v1_typed_unrepresentable_regions_are_normalized_not_invalid",
            ][..],
            "test result: ok. 33 passed; 0 failed; 0 ignored",
        ),
        (
            "project_sections",
            &[
                "object_and_positional_sections_keep_reserved_identity_and_equal_start_order_in_both_versions",
                "native_color_fallbacks_match_v1_kind_palettes_and_keep_valid_authored_channels",
                "colliding_invalid_kinds_and_invalid_temporal_owners_are_omitted_without_a_winner",
                "optional_empty_and_unavailable_section_pools_keep_their_original_dispositions",
                "raw_record_and_omitted_color_limits_and_foreign_or_stale_batches_fail_closed",
                "changed_final_sections_order_source_and_report_budgets_poison_completion",
                "section_and_transport_producers_compose_without_erasing_each_others_values",
                "positional_song_section_pools_use_real_present_or_absent_parent_anchors",
                "an_omitted_section_reservation_cannot_be_resurrected_in_the_final_candidate",
            ][..],
            "test result: ok. 9 passed; 0 failed; 0 ignored",
        ),
        (
            "project_transport",
            &[
                "object_and_positional_transport_match_actual_v1_records_in_both_versions",
                "required_defaults_optional_defaults_and_real_zero_domains_are_distinct",
                "tempo_scalar_goldens_use_direct_v1_bpm_decode_with_numeric_and_setter_evidence",
                "native_tempo_json_preserves_binary64_bits_and_rejects_invalid_values",
                "invalid_and_duplicate_temporal_rows_are_omitted_and_unique_rows_keep_final_coordinates",
                "raw_limits_and_omitted_nested_records_refuse_before_filtering",
                "invalid_optional_loops_have_explicit_absence_while_disabled_valid_bounds_survive",
                "changed_final_values_foreign_source_old_format_and_exhausted_budget_poison_reports",
                "apply_and_reporting_preserve_sections_and_unrelated_editor_intent",
                "malformed_present_pools_and_short_positional_defaults_keep_real_source_coordinates",
                "missing_or_unreadable_song_defaults_each_destination_at_the_real_parent",
                "short_positional_parents_never_become_their_missing_signature_or_grid",
            ][..],
            "test result: ok. 12 passed; 0 failed; 0 ignored",
        ),
        (
            "project_fresh_root_reservation",
            &["source_owner_reservation_continues_the_root_batch_without_reusing_root_ids"][..],
            "test result: ok. 1 passed; 0 failed; 0 ignored",
        ),
        (
            "project_global_controls",
            &[
                "global_objects_and_sequences_preserve_seconds_and_gain_in_both_versions_without_touching_other_owners",
                "missing_optional_globals_and_invalid_present_values_have_distinct_defaults_and_unknown_fields_are_retained",
                "authored_values_survive_runtime_ceilings_and_numeric_setter_zero_and_invalid_policies_are_pinned_per_path",
                "wrong_master_apply_and_final_owner_values_source_and_budget_mismatches_fail_closed",
                "field_limits_apply_before_global_unknowns_can_be_ignored",
                "accepted_v1_overflow_uses_its_finite_setter_and_rejected_overflow_has_an_explicit_native_default",
                "negative_underflow_and_rounded_setter_changes_preserve_each_normalization_in_order",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "project_return_set",
            &[
                "complete_returns_keep_source_identity_and_authored_order_in_final_report_coordinates",
                "invalid_and_all_colliding_returns_are_omitted_without_hiding_later_siblings",
                "optional_empty_pool_and_unavailable_parent_dispositions_are_distinct_without_fabricated_records",
                "foreign_empty_batch_and_trusted_field_limit_abort_and_final_set_role_value_source_budget_changes_poison",
            ][..],
            "test result: ok. 4 passed; 0 failed; 0 ignored",
        ),
        (
            "project_track_set",
            &[
                "shared_instance_tracks_keep_independent_mix_and_authored_source_order",
                "invalid_modes_and_all_colliding_owners_are_omitted_without_dropping_valid_tracks",
                "empty_pool_checks_allocation_and_roles_and_repairs_unavailable_required_input",
                "derived_automation_can_precede_source_tracks_but_cannot_reuse_an_omitted_reservation",
                "reordering_the_source_track_subsequence_poison_reports_even_when_roles_and_values_match",
                "automation_cannot_reuse_any_omitted_owner_ordinal_across_all_reserved_kinds",
                "final_track_set_values_instrument_roles_source_and_budget_falsifiers_poison_completion",
                "empty_track_projection_distinguishes_derived_automation_from_whole_array_defaults",
                "unavailable_track_parents_and_short_sequences_keep_real_anchors_and_budget_failures",
                "unavailable_track_pool_keeps_batch_roles_and_all_source_reservations_guarded",
                "tracks_refuse_to_capture_an_incomplete_note_reservation_guard",
            ][..],
            "test result: ok. 11 passed; 0 failed; 0 ignored",
        ),
        (
            "project_return_controls",
            &[
                "return_controls_match_real_v1_objects_and_sequences_in_both_versions",
                "optional_return_color_mute_and_description_are_source_defaults_while_required_leaves_are_native_defaults",
                "return_scalar_goldens_pin_clamps_rounding_native_zero_and_rejected_exponents_per_path",
                "return_reordering_and_apply_guards_preserve_stable_owners_and_unowned_sends",
                "return_controls_reject_ambiguous_owners_foreign_batches_and_trusted_field_overflow",
                "return_final_value_role_source_and_budget_failures_poison_completion_and_unknown_fields_are_reported",
                "short_positional_return_defaults_and_explicit_invalid_optional_fields_have_distinct_evidence",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "project_sends",
            &[
                "object_and_positional_sends_match_real_v1_defaults_clamps_and_zero_target_identity",
                "all_duplicate_targets_are_omitted_before_level_validation_and_valid_siblings_keep_source_order",
                "active_return_cycles_survive_native_validation_with_diagnostics_and_inactive_cycles_stay_inactive",
                "absent_empty_and_malformed_lists_and_bad_flags_have_explicit_field_dispositions",
                "raw_limits_fresh_batches_and_apply_preflight_refuse_before_any_send_mutation",
                "final_value_roles_retained_set_and_budget_changes_poison_send_reporting",
                "authored_send_lists_beyond_v1_runtime_capacity_are_kept_without_truncation",
                "level_normalizations_are_exact_per_path_for_rounding_clamps_native_zero_and_invalid_values",
                "derived_automation_tracks_can_precede_or_follow_send_preparation_without_becoming_send_owners",
            ][..],
            "test result: ok. 9 passed; 0 failed; 0 ignored",
        ),
        (
            "project_track_controls",
            &[
                "track_controls_match_actual_v1_object_and_positional_decoders_without_changing_instance_policy",
                "source_numeric_clamps_rounding_and_native_zero_are_reported_against_real_v1_values",
                "shared_instance_bindings_keep_different_track_mix_values_and_reordering_preserves_report_targets",
                "instrument_reference_defaults_invalid_identity_and_omitted_owner_dispositions_are_reported",
                "invalid_required_mode_never_becomes_instance_allocation_and_bad_leaves_have_explicit_defaults",
                "foreign_batches_retained_roles_final_values_and_report_budget_fail_closed",
                "omitted_instrument_resurrection_and_changed_retained_roles_poison_track_reporting",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "instrument_controls",
            &[
                "all_owned_fields_keep_values_and_original_object_or_sequence_paths",
                "numeric_decode_type_setter_and_native_defaults_have_distinct_dispositions",
                "source_u8_domains_clamps_and_native_authored_requests_are_separate",
                "malformed_siblings_missing_fields_and_unowned_context_are_preserved_explicitly",
                "stale_or_foreign_batches_bad_owners_limits_and_apply_mismatches_publish_nothing",
                "report_binds_source_owner_and_all_owned_values_and_poisoning_is_complete",
            ][..],
            "test result: ok. 6 passed; 0 failed; 0 ignored",
        ),
        (
            "patch_metadata",
            &[
                "object_and_positional_patch_metadata_preserve_every_value_with_real_owner_paths",
                "malformed_leaves_repair_independently_and_invalid_tag_rows_do_not_hide_valid_siblings",
                "missing_null_and_invalid_optional_fields_have_distinct_report_dispositions",
                "owner_provenance_required_patch_and_nested_limits_refuse_without_committing",
                "report_rejects_changed_metadata_foreign_source_missing_owner_and_budget_failure",
                "patch_specific_report_dispositions_explain_each_repair_and_empty_tag_result",
            ][..],
            "test result: ok. 6 passed; 0 failed; 0 ignored",
        ),
        (
            "project_metadata",
            &[
                "object_and_sequence_metadata_keep_separate_song_and_project_authors",
                "missing_invalid_and_null_fields_get_explicit_distinct_repairs",
                "credit_absence_invalid_owner_and_unknown_fields_are_not_silently_conflated",
                "report_rejects_foreign_source_changed_metadata_and_budget_exhaustion",
                "nested_record_budget_failure_aborts_metadata_construction",
                "missing_object_fields_keep_missing_coordinates_without_embedding_large_parents",
            ][..],
            "test result: ok. 6 passed; 0 failed; 0 ignored",
        ),
        (
            "project_owners",
            &[
                "all_domains_reserve_distinct_typed_owners_in_one_batch_without_committing",
                "ambiguous_invalid_absent_and_unreadable_owners_do_not_acquire_targets",
                "lookup_requires_source_and_original_batch_but_accepts_later_staging",
                "restore_and_unrelated_commits_invalidate_retained_batch_lookups",
                "stale_preflight_precedes_exhaustion_and_failed_batches_cannot_succeed",
                "exhaustion_inside_an_owned_instrument_returns_no_partial_book_or_committed_floor",
            ][..],
            "test result: ok. 6 passed; 0 failed; 0 ignored",
        ),
        (
            "project_census",
            &[
                "all_seven_identity_domains_keep_real_zero_and_full_source_widths",
                "collisions_keep_all_declarations_before_filtering_and_never_choose_a_winner",
                "malformed_owners_and_identity_leaves_have_distinct_source_dispositions",
                "missing_invalid_and_unavailable_collections_never_fabricate_source_owners",
                "pool_and_cumulative_limits_charge_collisions_and_malformed_rows_before_filtering",
                "lookups_refuse_foreign_equal_text_and_the_census_retains_its_source_lifetime",
                "source_versions_and_decoded_identity_keys_preserve_original_lexemes",
                "source_allocation_cursors_never_replace_declaration_identity_or_source_order",
                "positional_song_and_owner_records_keep_real_paths_and_mixed_collisions",
                "unreadable_pools_are_distinct_from_undeclared_keys_and_optional_absence",
            ][..],
            "test result: ok. 10 passed; 0 failed; 0 ignored",
        ),
        (
            "matrix_programs",
            &[
                "all_sixteen_matrix_roles_prepare_control_sources_without_module_parameter_knobs",
                "matrix_slot_alias_failures_and_invalid_keys_have_separate_owned_dispositions",
                "matrix_dialect_rejects_root_ports_and_knobs_but_retains_failed_authoring_text",
                "missing_empty_or_malformed_program_objects_never_fabricate_children",
            ][..],
            "test result: ok. 4 passed; 0 failed; 0 ignored",
        ),
        (
            "matrix_references",
            &[
                "raw_prefix_census_keeps_zero_duplicates_stale_types_and_skipped_visualizers",
                "string_suffix_upgrade_display_alias_and_plain_parse_fallback_stay_distinct",
                "numeric_bool_overflow_and_foreign_ids_never_use_positional_string_upgrade",
                "source_pool_limits_and_parameter_profile_mismatches_refuse",
            ][..],
            "test result: ok. 4 passed; 0 failed; 0 ignored",
        ),
        (
            "script_census",
            &[
                "declarations_and_inactive_saved_keys_have_deterministic_local_ids",
                "slot_one_aliases_are_censused_and_source_remains_owned",
                "invalid_source_is_retained_and_does_not_erase_saved_reservations",
                "lexical_selectors_match_compiler_inputs_without_resolving_identity",
                "missing_malformed_and_inactive_sources_have_distinct_dispositions",
                "saved_knobs_preserve_finite_requests_and_report_numeric_and_choice_routes",
                "saved_aliases_use_descriptor_precedence_and_sorted_last_write_without_rekeying_history",
                "invalid_active_requests_restore_sparse_defaults_but_foreign_identity_does_not_write",
                "failed_compilation_keeps_inactive_values_without_inventing_choice_or_zero_defaults",
                "slot_aliases_keep_last_successful_source_or_last_failed_authoring_text",
                "slot_alias_default_remaps_keep_origins_and_reset_removed_names",
                "saved_requests_shadow_carried_defaults_but_foreign_ids_keep_them",
            ][..],
            "test result: ok. 12 passed; 0 failed; 0 ignored",
        ),
        (
            "native_parameter_values",
            &[
                "every_actual_reference_free_constructor_has_complete_exact_canonical_reconstruction",
                "live_oracle_catalogue_covers_every_retained_reference_free_kind",
                "every_descriptor_choice_boolean_boundary_and_interior_value_reconstructs_its_actual_effective_state",
                "zero_policies_and_fixed_role_bounds_are_explicit",
                "incomplete_mseg_snapshots_refuse_and_the_explicit_materializer_preserves_dormant_edits",
                "incomplete_duplicate_foreign_alias_and_reference_bearing_inputs_refuse_atomically",
                "reverse_reader_never_hides_legacy_clamping_and_nonfinite_values_never_become_defaults",
                "canonical_domain_failure_reports_the_actual_owner_and_field",
                "recorded_binary32_width_preserves_integer_roles_and_signed_zero_but_refuses_disappearing_values",
                "observation_settings_match_actual_constructors_and_setters_without_runtime_state",
                "matrix_source_role_replay_matches_actual_constructors_and_numeric_setters",
                "hosted_matrix_numeric_roles_match_actual_factory_setters_in_both_versions",
                "hosted_matrix_profile_bounds_raw_input_and_never_imports_patch_aliases_or_programs",
                "every_covered_unhosted_kind_admits_actual_constructor_data_in_both_source_versions",
                "matrix_source_defaults_alias_order_foreign_ids_and_context_failures_are_explicit",
            ][..],
            "test result: ok. 15 passed; 0 failed; 0 ignored",
        ),
        (
            "parameter_objects",
            &[
                "public_parameter_paths_reject_missing_positional_members_without_internal_record_binding",
                "missing_empty_and_wrong_shaped_objects_have_distinct_default_policies",
                "out_of_range_mid_side_gains_report_the_v1_setter_repair",
                "out_of_range_tilt_pivot_reports_the_v1_setter_repair",
                "malformed_leaf_restores_constructor_and_alias_targets_after_edits",
                "decoded_v1_key_order_and_shadowed_values_are_reported",
                "unknown_and_additive_values_keep_escaped_locations_and_lexemes",
                "numeric_type_setter_and_canonicalization_rows_bind_final_values",
                "report_source_node_and_budget_failures_poison_completion",
                "parameter_binding_version_and_location_errors_refuse_conversion",
                "intermediate_boolean_and_choice_defaults_are_explicit_in_version_two",
                "non_zero_v1_envelope_curves_report_adr_0105_playback_difference",
                "version_two_wire_shape_and_exact_budget_are_pinned",
                "patch_wire_rejection_preserves_authored_values_with_repair_evidence",
            ][..],
            "test result: ok. 14 passed; 0 failed; 0 ignored",
        ),
        (
            "sampler_resources",
            &[
                "reference_interpretation_preserves_object_ids_and_detects_u64_saturation_exactly",
                "complete_derived_maps_preserve_entities_and_keep_sample_regions_inactive",
                "sampler_scalar_seed_preserves_native_requests_and_never_treats_ids_as_scalars",
                "source_metadata_observations_distinguish_salvage_from_v1_whole_table_defaults",
                "unavailable_resources_stay_classified_and_entity_budgets_are_exact",
                "modified_library_values_and_foreign_source_observations_refuse",
                "node_replay_distinguishes_final_selection_hydration_and_unavailable_predecessors",
                "version_five_reports_intended_maps_and_hydration_without_changing_older_profiles",
                "sampler_report_binding_failures_poison_completion_and_cloned_evidence_cannot_retarget",
                "sampler_traces_reject_modified_nodes_maps_and_missing_library_bindings",
                "sampler_report_resource_budgets_and_metadata_hydration_differences_are_explicit",
                "graph_parent_reports_sampler_maps_and_omits_unavailable_nodes_with_dependent_edges",
                "zero_selection_and_unavailable_writes_keep_hydration_exact_ids_and_single_omissions",
                "unavailable_aliases_and_differing_hydration_roots_have_typed_observations",
                "converted_sampler_round_trips_native_identity_assets_and_report_source_lifetimes",
                "standalone_reports_refuse_real_project_sample_evidence_on_public_and_direct_paths",
            ][..],
            "test result: ok. 16 passed; 0 failed; 0 ignored",
        ),
        (
            "output_source",
            &[
                "mono_category_and_voice_terminal_selectors_remain_independent_of_declaration_order",
                "duplicate_voice_declarations_replace_descriptors_but_skipped_observations_do_not",
                "source_only_nodes_and_original_cable_order_decide_the_rejected_cycle_and_mono_sink",
                "empty_unconnected_and_positional_graphs_preserve_absence_and_connected_sink_priority",
                "raw_pool_limits_precede_filtering_and_missing_pools_do_not_fabricate_silence",
                "invalid_declarations_and_cables_cannot_replace_a_valid_source_voice_node",
                "repaired_row_absence_is_distinct_from_decoded_rows_with_runtime_skipped_ids",
            ][..],
            "test result: ok. 7 passed; 0 failed; 0 ignored",
        ),
        (
            "instrument_outputs",
            &[
                "native_output_keeps_mono_meaning_while_both_channel_bindings_remain_inspectable",
                "source_cycle_selection_retains_the_last_sink_after_cycle_rejection",
                "fooglers_selected_output_keeps_its_native_endpoint",
                "ambiguous_selection_keeps_native_absence_without_replacement",
                "readable_source_topology_absence_has_no_selected_owner_omission_diagnostic",
                "foreign_source_original_batch_and_changed_native_kind_cannot_acquire_bindings",
                "apply_and_final_report_reject_graph_tampering_and_every_failure_poisons_completion",
                "positional_owner_and_patch_coordinates_bind_without_fabricated_object_paths",
                "repaired_row_coordinates_remain_in_receipt_with_patch_scope_report_diagnostic",
                "root_script_output_ports_require_the_qualified_control_or_stereo_domain",
            ][..],
            "test result: ok. 10 passed; 0 failed; 0 ignored",
        ),
        (
            "instrument_preparation",
            &[
                "composed_owner_keeps_controls_metadata_graph_order_output_groups_and_unknown_fields",
                "missing_or_unreadable_required_patch_returns_same_batch_and_does_not_lose_valid_siblings",
                "a_constructed_omitted_owner_cannot_be_reported_as_absent",
                "whole_project_sidechain_pass_can_bind_after_independent_instrument_construction",
                "default_tampering_and_child_budget_failure_poison_the_aggregate_report",
                "missing_sampler_scope_is_a_fatal_handoff_instead_of_an_unsupported_kind_omission",
                "sampler_resources_compose_in_the_original_owner_batch_and_emit_the_v5_report",
                "foreign_resources_fresh_batches_and_trusted_graph_limits_fail_without_committing",
                "decoded_wave_assets_and_selected_sampler_maps_survive_composition_with_v5_only_reporting",
                "resources_from_the_same_capture_in_another_batch_are_rejected_before_construction",
                "positional_instrument_and_patch_records_keep_indexed_source_paths_end_to_end",
                "instrument_set_binds_forward_and_cyclic_sidechains_and_reports_every_retained_owner",
                "instrument_set_omits_all_colliding_and_broken_owners_without_replacing_sidechain_targets",
                "instrument_set_report_refuses_removed_owners_and_added_owners_after_an_empty_preparation",
                "instrument_set_checks_original_batch_repairs_unavailable_pools_and_aborts_on_late_child_failure",
                "empty_instrument_projection_keeps_unavailable_census_and_rejects_source_budget_and_field_limits",
            ][..],
            "test result: ok. 16 passed; 0 failed; 0 ignored",
        ),
        (
            "instrument_groups",
            &[
                "one_instrument_group_retains_voice_effect_members_ports_color_and_position",
                "group_identity_collisions_include_malformed_siblings_and_keep_full_u32_unique_owner",
                "competing_memberships_are_removed_everywhere_without_source_order_winner",
                "duplicate_exposures_wrong_directions_missing_members_and_omitted_nodes_keep_valid_siblings",
                "positional_records_and_short_defaults_keep_actual_coordinates_and_unknown_tails",
                "raw_and_nested_limits_are_charged_before_invalid_or_colliding_owners_are_filtered",
                "final_group_and_native_port_shape_tampering_poison_report_completion",
                "native_layout_and_group_reordering_preserve_stable_report_destinations",
                "foreign_capture_and_a_fresh_batch_cannot_reuse_source_scoped_group_bindings",
            ][..],
            "test result: ok. 9 passed; 0 failed; 0 ignored",
        ),
        (
            "graph_parts",
            &[
                "keyboard_panner_cycle_keeps_the_first_two_cables_and_reports_the_closing_edge",
                "tagged_unit_discriminators_follow_actual_enum_decoding_without_accepting_invalid_payloads",
                "mixed_record_collisions_and_positional_pool_limits_precede_content_filtering",
                "positional_patch_modules_positions_and_connections_keep_real_source_coordinates",
                "positional_script_audio_script_and_matrix_bind_values_programs_and_reports",
                "every_reference_free_kind_retains_headers_values_positions_and_fresh_entity_bindings",
                "census_omits_all_canonical_collisions_and_every_dependent_connection",
                "direct_position_decode_defaults_underflow_signed_zero_and_additive_fields_are_reported",
                "duplicates_renames_cycles_bad_ports_and_malformed_tuples_have_explicit_dispositions",
                "bindings_refuse_foreign_captures_and_scopes_and_reports_follow_native_reordering",
                "omitted_owner_required_pools_and_trusted_limits_never_publish_partial_parts",
                "header_edge_layout_source_and_report_budget_failures_poison_completion",
                "stale_prefixes_keep_declared_types_and_prefix_based_port_migration",
                "pending_kinds_binding_states_and_foreign_instrument_pairs_refuse_false_reports",
                "vowel_cv_reports_block_size_sensitivity_only_for_a_connected_input",
                "keyboard_panner_and_its_left_output_are_retained_without_hiding_pending_native_consumers",
                "script_forward_references_bind_ports_native_fields_and_logical_knobs_before_reporting",
                "script_missing_cross_graph_and_invalid_references_preserve_source_without_zero_bindings",
                "script_reports_reject_old_profiles_and_changed_values_and_poison_completion",
                "audio_script_keeps_structural_right_cables_and_reports_sparse_and_shadowed_values",
                "mseg_fixed_roles_and_monitor_fields_bind_declared_native_parameter_keys",
                "slot_alias_reports_preserve_selected_source_carried_values_and_failed_text",
                "carried_default_reports_follow_saved_resets_without_claiming_stale_values",
                "matrix_native_slots_and_owned_children_bind_the_complete_forward_graph",
                "matrix_missing_cross_graph_and_normalized_sources_have_explicit_smallest_omissions",
                "matrix_parent_and_child_tampering_and_old_report_profiles_poison_completion",
            ][..],
            "test result: ok. 26 passed; 0 failed; 0 ignored",
        ),
    ];
    // Keep packages separate so their dev-dependencies cannot unify features.
    // Within a package Cargo can build all selected integration targets together.
    let run = |package: &str, args: &[&str], exact: &[&str]| {
        let mut command = std::process::Command::new(&cargo);
        command
            .args([
                "test",
                "--locked",
                "--offline",
                "--color",
                "never",
                "-p",
                package,
            ])
            .args(args);
        // Cargo's default verbosity identifies each integration test path.
        command.args([
            "--config",
            "term.verbose=false",
            "--config",
            "term.quiet=false",
        ]);
        if !selected.is_empty() {
            command.args(["--features", &selected]);
        }
        if !exact.is_empty() {
            command
                .args(["--", "--exact", "--test-threads=1"])
                .args(exact);
        }
        let output = command
            .env("CARGO_TARGET_DIR", &target)
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .current_dir(root)
            .output()
            .expect("feature controls run");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(
            output.status.success(),
            "{features} {package}: {stdout}{stderr}"
        );
        (stdout, stderr)
    };
    let targets = controls
        .iter()
        .flat_map(|(name, _, _)| ["--test", *name])
        .collect::<Vec<_>>();
    let (stdout, stderr) = run("synth_v1_import", &targets, &[]);
    if let Err(error) = check_import_suites(&controls, &stdout, &stderr) {
        panic!("{features}: {error}\n{stdout}{stderr}");
    }
    {
        let (stdout, _) = run("synth_project_v2", &["--test", "project_fresh_root"], &[]);
        for name in [
            "fresh_root_has_twelve_degrees_and_correct_pitch_across_every_midi_key",
            "root_allocations_are_unique_and_the_original_uncommitted_batch_continues",
        ] {
            assert!(
                stdout.contains(&format!("test {name} ... ok")),
                "{features} project_fresh_root: {stdout}"
            );
        }
        assert!(
            stdout.contains("test result: ok. 2 passed; 0 failed; 0 ignored"),
            "{features} project_fresh_root: {stdout}"
        );
    }
    let oracles = [
        "ignored_global_param_value_shape_admission_uses_the_actual_v1_untagged_decoder",
        "root_composition_source_fixture_is_admitted_by_the_actual_v1_project_decoder",
        "complete_conversion_focus_policy_matches_actual_v1_source_identity_and_order",
        "unhosted_mod_grid_fixture_matches_production_factory_refusal_and_standalone_setter_laws",
        "automation_source_loader_keeps_duplicate_ticks_and_applies_normalized_value_decode",
        "automation_instrument_lookup_uses_lowest_voice_graph_id_before_descriptor_matching",
    ];
    let (stdout, _) = run(
        "pertylizer",
        &[
            "--no-default-features",
            "--test",
            "native_project_parameters",
        ],
        &oracles,
    );
    for name in oracles {
        let row = format!("test {name} ... ok");
        assert!(
            stdout.lines().any(|line| line == row),
            "{features}: {stdout}"
        );
    }
    assert!(
        stdout.contains("test result: ok. 6 passed; 0 failed; 0 ignored"),
        "{features}: {stdout}"
    );
}

// Cargo prints target headers to stderr and runs test binaries sequentially.
// Match each header to one libtest block in execution order. Cargo may reorder
// --test arguments. Missing or ambiguous evidence must fail the matrix.
fn check_import_suites(
    controls: &[(&str, &[&str], &str)],
    stdout: &str,
    stderr: &str,
) -> Result<(), String> {
    let mut expected = controls
        .iter()
        .map(|&(key, names, summary)| (key, (names, summary)))
        .collect::<std::collections::BTreeMap<_, _>>();
    if expected.len() != controls.len() {
        return Err("duplicate import target".into());
    }
    let mut headers = stderr
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix("Running "));
    let mut rows = Vec::new();
    for line in stdout.lines() {
        if line.starts_with("test ") && !line.starts_with("test result:") {
            rows.push(line);
        } else if line.starts_with("test result:") {
            let header = headers.next().ok_or("missing Cargo target header")?;
            let path = header
                .split_once(" (")
                .ok_or_else(|| format!("unexpected Cargo header {header}"))?
                .0;
            let name = path
                .rsplit(['/', '\\'])
                .next()
                .and_then(|s| s.strip_suffix(".rs"))
                .ok_or_else(|| format!("unexpected test path {path}"))?;
            let (names, summary) = expected
                .remove(name)
                .ok_or_else(|| format!("unexpected or repeated target {name}"))?;
            if !line.starts_with(summary) {
                return Err(format!("{name}: expected {summary}, found {line}"));
            }
            for test in names {
                let row = format!("test {test} ... ok");
                if !rows.contains(&row.as_str()) {
                    return Err(format!("{name}: missing {row}"));
                }
            }
            rows.clear();
        }
    }
    if let Some(header) = headers.next() {
        return Err(format!("target without results: {header}"));
    }
    if !rows.is_empty() {
        return Err(format!("test rows without summary: {rows:?}"));
    }
    if !expected.is_empty() {
        return Err(format!(
            "unmatched import results, remaining targets {:?}",
            expected.keys()
        ));
    }
    Ok(())
}

#[test]
fn import_matrix_checks_each_target_independently() {
    let summary = "test result: ok. 1 passed; 0 failed; 0 ignored";
    let controls = [
        ("one", &["alpha"][..], summary),
        ("two", &["beta"][..], summary),
    ];
    let headers = "     Running tests/two.rs (out/two)\n     Running tests\\one.rs (out/one)\n";
    let output = format!(
        "test beta ... ok\n{summary}; 0 measured\n\ntest alpha ... ok\n{summary}; 0 measured\n"
    );
    check_import_suites(&controls, &output, headers).unwrap();
    for invalid in [
        format!("{output}test extra ... ok\n"),
        output.replace("beta", "alpha"),
        output.replace("1 passed", "2 passed"),
        output.replace("0 ignored", "1 ignored"),
    ] {
        assert!(check_import_suites(&controls, &invalid, headers).is_err());
    }
    for invalid in [
        format!("{headers}     Running tests/extra.rs (out/extra)\n"),
        headers.replace("two", "one"),
        headers.replace("two", "other"),
        headers.lines().next().unwrap().to_owned(),
    ] {
        assert!(check_import_suites(&controls, &output, &invalid).is_err());
    }
    assert!(check_import_suites(&controls, "", headers).is_err());
}

fn check_consumer_format(root: &Path, fixture: &Path) {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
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
}

fn run_normal_consumer(
    root: &Path,
    fixture: &Path,
    target_name: &str,
    features: &str,
    filter: Option<&str>,
) -> String {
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
    let mut command = std::process::Command::new(cargo);
    command
        .args(["test", "--locked", "--offline", "--manifest-path"])
        .arg(fixture)
        .args(["--all-targets", "--color", "never"]);
    if !features.is_empty() {
        command.args(["--features", features]);
    }
    if let Some(filter) = filter {
        command.arg(filter).args(["--", "--nocapture"]);
    }
    let output = command
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_PROFILE_DEV_DEBUG", "0")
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

#[test]
fn production_project_archive_uses_approved_rust_codec_dependencies() {
    let root = repo_root();
    let manifest = read(&root.join("crates/synth_project_v2/Cargo.toml"));
    let normal = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap()
        .split("[dev-dependencies]")
        .next()
        .unwrap();
    for declaration in [
        r#"zip-v2 = { workspace = true }"#,
        r#"flate2 = { version = "1.1.11", default-features = false, features = ["zlib-rs"] }"#,
        r#"crc32fast = "1.5.6""#,
    ] {
        assert!(
            normal.lines().any(|line| line == declaration),
            "missing approved normal edge: {declaration}"
        );
    }
    let workspace = read(&root.join("Cargo.toml"));
    for declaration in [
        r#"zip = { version = "=8.6.0", default-features = false, features = ["deflate"] }"#,
        r#"zip-v2 = { package = "zip", version = "=9.9.0", default-features = false, features = ["deflate"] }"#,
    ] {
        assert!(
            workspace.lines().any(|line| line == declaration),
            "missing qualified codec: {declaration}"
        );
    }
    let app = read(&root.join("crates/pertylizer/Cargo.toml"));
    assert!(app.lines().any(|line| line == "zip = { workspace = true }"));
    let lock = read(&root.join("Cargo.lock"));
    assert!(
        !lockfile_direct_dependencies(&lock, "synth_v1_import")
            .iter()
            .any(|name| name == "zip")
    );
    let fixture =
        root.join("crates/synth_project_v2/tests/fixtures/serialization_probe/Cargo.toml");
    let graph = serialization_graph(&fixture, "normal,build", false);
    assert!(
        graph
            .iter()
            .any(|(name, version)| name == "zip" && version.starts_with("v9."))
            && !graph
                .iter()
                .any(|(name, version)| name == "zip" && version.starts_with("v8.")),
        "native production dependencies must use ZIP 9 without the V1 reader"
    );
    for expected in ["zip", "flate2", "crc32fast", "zlib-rs"] {
        assert!(
            graph.iter().any(|(name, _)| name == expected),
            "missing production codec: {expected}"
        );
    }
    for forbidden in [
        "libz-sys",
        "libz-ng-sys",
        "bzip2-sys",
        "lzma-sys",
        "zstd-sys",
    ] {
        assert!(
            !graph.iter().any(|(name, _)| name == forbidden),
            "archive gained a native compression backend: {forbidden}"
        );
    }
}

#[test]
fn application_file_identity_dependency_is_only_a_windows_normal_edge() {
    let manifest = read(&repo_root().join("crates/synth_native_files/Cargo.toml"));
    assert_eq!(manifest.matches("same-file").count(), 1);
    let mut section = "";
    let mut declarations = 0;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = line;
        }
        if line == r#"same-file = "1.0.6""# {
            assert_eq!(section, "[target.'cfg(windows)'.dependencies]");
            declarations += 1;
        }
    }
    assert_eq!(declarations, 1);
}
