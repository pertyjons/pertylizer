# Phase 10D bundled project conversion and exit audit

Status: Active audit. The original master-plan work and exit requirements remain
authoritative; no phase exit or production handler is claimed.

## Findings at audit start

The corpus inventory names 28 projects across both required roots: 27 JSON files
and one ZIP bundle. Before this checkpoint, the complete model conversion corpus
exercised only the 17 JSON examples in assets/examples/projects. The application's
corpus test verified inventory hashes/container/version, while the bundled ZIP
tests exercised container dispatch and the sample/Sampler components. Those
controls did not establish whole-project conversion and native round trips for
all 28 inputs. The new construction control now supplies that scoped evidence.

The consumer-boundary control initially failed on the already used
captured_builtin_conversion.rs helper. Its development-only include was confined
to native_builtin_projects.rs but absent from the explicit source inventory.
That inventory and caller check are now repaired. The JSON feature-union matrix
also expected 13 sample-library controls despite the actual 14. Its repaired
registration then exposed the stale source_capture count: six expected versus
seven actual. Both additional controls are now explicitly registered by name.
Historical full-gate receipts do not qualify the current worktree.

## Executed construction and review checkpoint

Both corpus controls pass, covering all 28 original file hashes and the full
native construction/reread path. The ZIP produces 18 canonical assets; fresh
reconstructed asset allocations preserve their exact bytes and IDs. All nine
builtin controls also pass, including both actual native package runtime probes.
Headless native_project_parameters Clippy and the repaired source-consumer
boundary control pass. Fast documentation checks and all 52 checker tests pass.

The [independent read](reviews/phase-10d-corpus-audit-review.txt) confirms the
construction, input bounds/CRC scope, dev-only include constraints and all work/
exit/32-command mappings. It reports two blockers, read and reported before
repair: the additional source_capture test was still absent from the JSON
feature matrix, and this frame described its initial findings in the present
tense. The matrix now names all seven source_capture controls, and the findings
above are explicitly historical. The first full boundary run ended with 20
passing controls and that matrix failure. The same refreshed run then completed
with exit zero: [all 21 boundary controls pass](reviews/phase-10d-boundary-matrix-result.txt),
including the eight JSON-feature combinations. This is not a full repository
result.

The [focused reread](reviews/phase-10d-corpus-audit-focused-review.txt) closes
both source/document findings without a remaining blocker. Runtime acceptance
was explicitly conditional on that same refreshed run finishing with the JSON
feature-union control successful and all 21 boundary tests passing. The observed
terminal result now satisfies that condition. No Rust changes were applied to
the main worktree during the qualifying run; ongoing coverage implementation
remains isolated. These results close the reviewed boundary repair only, not
source completeness or any original phase exit.

## Falsifiers and implementation boundary

Run every inventory entry through the actual complete converter, including the
ZIP's complete captured member inventory. Verify original file hashes, retained
source/report provenance, complete native validation, fresh asset reconstruction,
semantic digest and deterministic native envelope re-encoding. A skipped entry,
partial conversion, lost report/source, asset mismatch or changed digest blocks
this construction checkpoint. Reads use explicit fixture bounds and retain the
ZIP reader's CRC errors; this is a trusted bundled-input test, not a production
archive admission implementation.

Keep inventory and helper include checks exact. Register the actual development
consumers and pin their only include sites; retain all normal/build edge
prohibitions. Register the fourteenth sample-library and seventh source-capture
controls by name and expected successful counts rather than weakening the
JSON-feature matrix assertion.

This construction checkpoint does not prove an empty unexplained-loss set.
Report verification proves binding to the final native document, not producer
coverage of every source leaf. A separate source-field/disposition audit remains
required by the full corpus exit. No generic ancestor Exact/Normalized row or
Unqualified notice may be treated as automatic descendant transfer evidence.

## Remaining exit scope

Maintain a requirement-by-requirement evidence map for the complete master-plan
scope, including P10C-R003, actual application native/import handlers, format
selection and resaved examples/schema fixtures, source-field completeness,
programmatic constructors and runtime exclusions, assets/provenance/retention,
two renderer rates and all 32 required repository gate commands. Uncertain or
partial evidence stays open. Production archive dependencies, native recovery
publication/version 3 and the application-to-model normal edge still await their
specific maintainer approvals. No pending proposal is applied by this work.
