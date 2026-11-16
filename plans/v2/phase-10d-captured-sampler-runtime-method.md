# Captured standalone Sampler runtime qualification

Status: implemented, independently reviewed and qualified by scoped controls.
Full Phase 10D and repository qualification remain open.

Exercise the complete captured Patch and GroupTemplate producers through the
existing native preset import and explicit template PatchOutput host. Reuse
their actual copy, note, compile and Core render route; do not introduce a
compiler, transport, production dependency, source-project wrapper or new host.
This is a resource-bearing fixture qualification, not the builtin corpus or
original-session/V1 sound equivalence.

The source declares one Sampler and one Amplifier connected in that order.
The template host explicitly selects that fixture's unique Amplifier `out`
endpoint from the actual typed package. Assert the two expected node kinds;
labels, display order and allocation ordinals do not select an endpoint. Add
the explicit `Captured Sampler runtime` fixture label to the existing host kind
validation policy, requiring an Amplifier output just as the native voice
control does; all other host validation remains unchanged.
Provide a separate declared export with two mono float WAVs and real metadata.
The complete producer must retain only the final selected sample/map and their
exact asset closure and return report version 2. Reopen the JSON body/manifest
through the native codec and reconstruct every asset independently from its
encoding and copied bytes using CanonicalAsset::from_bytes in a fresh store.
Check content identity, byte equality and distinct byte allocations before
validating the reopened package. This is separate asset-byte admission, not ZIP
I/O or an archive round trip. Drop the original local capture/package before
using the reopened package in the host; diagnostic captures deliberately remain
held by the report. Check the exported report version, both header inventories,
rows from both scopes, separate retained capture identities and exact reference
coordinates/source IDs/assignment/final-binding history after reopening and again
after rendering. The report must still verify the reopened package.

Use three matched inputs per source kind. In the baseline, a source reference
to sample 7 is overwritten by sample 8 through the frozen V1 object-reference
alias law. The second input changes only the unused sample 7's PCM amplitude;
the native package and observed rendered output metrics must be identical. The
third changes only selected sample 8's PCM amplitude; it must produce finite,
audible output with a different peak. Also compare a direct sample-8 reference
with the overwritten history: native package bytes must agree, while report
history differs. Every run requires successful compilation, never a named
exclusion, and exactly two authored source nodes. Reuse the existing 12-TET,
zero-glide, seed-42, stereo 44.1 kHz host unchanged.

Falsifiers: a missing asset is treated as silence or a source-owned exclusion;
unused historical resources affect the native closure or rendered observations;
changing the selected WAV does not affect audio; a host changes imported fields;
the reopened package loses assets; source scopes merge; or a diagnostic report
is mistaken for runtime/publication/storage authority. The existing host checks
still enforce exact copy mappings and unchanged authored fields. Optional
implementation detail does not block acceptance. Independent final review and
affected tests are required; full Phase 10D/repository gates remain separate.


## Review repairs under qualification

The [independent runtime read](reviews/phase-10d-captured-sampler-runtime-review.txt)
confirmed PCM causality, package exclusion of unused resources and both actual
host routes. It blocked shared asset leases being mistaken for independent
byte reopening, and missing explicit report-version/source-scope assertions.
Findings were read and reported before adding fresh byte allocations and the
checks above. Its optional history note is addressed with exact reference rows.
A focused reread and affected tests must verify the repair.

The changed source-rate test expectation in sampler_runtime_bridge predates
this runtime fixture. It belongs to the separately reviewed
[host-profile bank integration](phase-10d-work.md#host-profile-sampler-bank-integration-checkpoint),
[bank read](reviews/phase-10d-rate-bank-review.txt),
[job read](reviews/phase-10d-rate-jobs-review.txt) and
[decision reread](reviews/phase-10d-rate-bank-decision-focused-review.txt).
No rate-preparation implementation or expectation is changed in this scope.


## Scoped qualification

The [focused reread](reviews/phase-10d-captured-sampler-runtime-focused-review.txt)
resolves all three blockers and the optional history weakness. It confirms
independent asset-byte allocation, report version and both scopes, exact
reference history and both actual host routes. Its non-blocking observation
that only the baseline report is rechecked after rendering requires no repair:
ConversionReport is immutable; every case is checked after reopening, and the
baseline is checked again after rendering. The rate-preparation dependency is
traced to the earlier independent bank review above.

The default runtime control passes all four matched inputs for each source
kind. Both produce 192 post-latency stereo frames; baseline, direct reference
and changed-unused-WAV peaks are 0.2, while the changed-selected-WAV peak is 0.1.
These are observed fixture values, not V1 parity or audio golden thresholds.
The mixed-source model regression passes 1,934 tests across 106 suites (four
ignored). All nine application builtin controls and all-target mixed-source
model Clippy pass. Evidence and all 52 documentation-checker tests pass; final
mechanical documentation/format/diff checks are rerun after this status update.
No manifest, feature, native/report format, rate-bank behaviour or shipping edge
changes. Full core/repository gates remain due before commit/phase exit.
