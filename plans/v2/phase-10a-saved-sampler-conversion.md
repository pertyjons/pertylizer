# Phase 10A saved sampler values and reference conversion

Status: bounded sampler value/reference boundary implemented and verified. The full 10A Work scope,
[saved performance frame](phase-10a-saved-performance-integration.md) and
[owned patch frame](phase-10a-owned-patch-integration.md) remain binding.

## Falsifier and actual source asymmetry

V1's `Sampler::descriptor` declares seven scalar/choice controls and the hidden
`sample_select` reference. `SynthSession::set_parameter` resolves that descriptor;
`ParamValue::to_param` preserves the exact u64 ID and the setter stores it.
`project_apply::push_loaded_sample_data` separately reads exactly the saved
`sample_select` key with `ParamValue::SampleId`, treats zero as unassigned and
hydrates PCM by a library lookup. `LoadSampleData` does not change the selected-ID
field. Thus a post-hydration parameter snapshot retains selection but does not
prove which PCM arrived. These statements require actual constructor, decoder,
session acceptance and module hydration controls before acceptance.

Converting the seven values correctly while silently choosing the wrong PCM,
rounding a u64 source ID, reinterpreting that ID as a canonical map ID, using a
foreign/stale destination capture, or treating a scalar agreement as complete
sample/audio fidelity falsifies the boundary. Missing binding, malformed input,
or an unqualified effective value must refuse the complete returned candidate.
Optional implementation detail does not block; a contract hole does.

## Intended boundary

Add a bounded saved sampler parameter preparation API alongside the existing
eighteen reference-free module API. Reuse its raw parameter parser, exact numeric
lexemes, descriptor lookup/order, scalar conversions, alias ledger and exact
authored/effective comparison. Preserve the old API's explicit sampler refusal;
do not add required arguments or reinterpret its existing behavior.

Require the actual complete fresh constructor snapshot: seven fields plus the
zero `SampleSelect`. Validate every field, duplicate and missing value. Apply
the saved seven fields in V1 BTree order using actual descriptor lookup. Treat
each saved key resolving to the hidden reference separately; require a strict
closed object with one u64 `sample_id`. Never pass it through f32. Preserve
BTree-order alias updates and shadow dispositions, and validate every reference
object even if later shadowed. Determine hydration only from the exact
`sample_select` key: display-name aliases may change the stored ID but do not
cause V1's project hydration. If the final effective selection differs from that
exact-key hydration selection (or unassigned zero when absent), refuse the whole
capability. Absent versus explicit zero remains reported. Invalid present
encodings refuse even where V1 hydration would skip them. The original source
text and reference update ledger remain separate from the scalar ledger. An
unused, shadowed source ID needs no target binding; the final hydrated selection
must have one explicit checked binding.

Use a captured explicit source binding service under the central copy/conversion
module. Host-supplied declarations bind typed legacy `synth_core::SampleId` to
typed canonical sample and map identities in one validated ProjectSnapshot.
The plan owns the parsed SavedNativeParameters, so preparation cannot substitute
a parameter object from another source. Drafts retain an opaque plan token and
can reject another plan even when source bytes/IDs happen to be equal.
This is trusted source-library conversion context, not proof that arbitrary PCM
was decoded from an original external file. Reject duplicate source bindings,
missing maps/samples and a map whose zone references another canonical sample.
Nonzero source IDs require exactly one zone and an explicit matching sample.
The zero sentinel requires an explicitly bound empty map and no sample. Never
search by name, position or equal numeric value. Several source bindings may
explicitly share a canonical target; that sharing must not be inferred.

Preparation resolves the parsed source through this service before producing a
full SamplerDefinition with its actual seven values and the checked map ID.
The draft retains its source binding and destination snapshot. A separate
admission compares seven authored values with the actual V1 loaded effective
values and compares the typed selected ID exactly with the resolved saved
selection. The selected ID and checked hydration selection must agree before a
bound definition is returned. Hydration itself does not change that ID. A stale,
changed or foreign runtime sample selection refuses rather than rebinding the
already prepared canonical definition.

The returned object retains the binding/capture and exposes a current-destination
check using the existing DocumentRevisionOwner law. Producing a DTO does not
publish it or confer mutation authority; a caller must still stage the complete
graph, preserve allocation floors, validate references/assets and publish under
the existing revision transaction. This boundary does not modify ModuleState
batch APIs, install sound, implement the whole source-library importer or enable
a shipping consumer. Subsequent whole-module orchestration must use this same
bound definition, rather than bypassing the service.

## Required witnesses and gate

Use the actual V1 factory/descriptor/setter/getter, raw ParamValue decoder,
session lookup acceptance and module PCM hydration. Cover all seven saved fields,
both choice vocabularies, numeric legacy encodings, constructor defaults,
u64 maximum and neighbors beyond f32 precision, zero/absent selection, malformed
and duplicate reference objects, unknown keys, overflow/underflow, alias order,
effective level saturation, missing/foreign/stale bindings and wrong map/sample
relationships. Stage a bound sampler in a real canonical candidate, validate,
commit/reload and duplicate using the central service. Source lookup follows
the retained capture after caller data reorder and never aliases by ordinal.

Run the complete repository gate, including core/evidence and relevant application
conformance tests, because the additive conversion API is a new capability; no
feature, dependency, persisted format, unsafe code or shipping edge is needed.
Obtain a fresh design consultation for the hydration/snapshot asymmetry before
implementation and a final bounded review for reference/capture behavior.
Use the established branch-only same-family waiver if the qualifying reader
remains unavailable. All six prior contract approval scopes stay pending.


## Initial consultation correction

The first consultation found a blocking false premise: the hidden reference was
missed during source inspection, so the original frame incorrectly required an
assigned sampler's effective selected ID to remain zero. No implementation was
written under that frame. The repaired law checks exact nonzero selected IDs,
retains the distinct exact-key hydration rule and refuses alias-induced
selection/hydration disagreement. A focused reread must accept this repair before
implementation.

The focused design reread accepted the corrected reference/hydration law. A real
V1 probe already passes for descriptor/session acceptance, exact selected IDs at
zero, 16777217 and the two largest u64 values, unchanged selection after PCM
hydration, and descriptor alias acceptance with no exact hydration key. The
plan-owned source and opaque token follow the existing legacy-module service
pattern and will receive the final code review with the complete artifact.

The first core-gate attempt caught a packaging violation: the application boundary
allows exactly the existing named conformance file, while the new tests initially
lived in a nested helper file. The unchanged dependency guard rejected that second
physical source. All eight new tests were moved into the existing conformance
file, preserving the guard and the sole development consumer. The failed attempt
is not positive verification evidence. The final complete gate covers the repaired
source arrangement.


## Verification evidence

The [quality record](reviews/phase-10a-saved-sampler-quality-results.json)
retains 32 successful complete-gate commands, 131 Rust source hashes and 68 other
frozen inputs. The final run passed without warnings or errors, including the
unchanged sole-application-consumer guard, all configurations and Rust 1.98.
Eight new tests run within the existing 56-test application conformance suite.
They include 64 individual scalar/choice and display-name controls, exact u64
selection/defaults, malformed/duplicate reference rejection, alias history and
hydration disagreement, binding/constructor/effective-state refusal, and actual
canonical publication, strict reload and central graph/sample/map duplication.
The old eighteen-module preparation entry point still refuses sampler.

The earlier proposals remain byte-identical. The
[full-tree patch record](reviews/phase-10a-saved-sampler-patch-application-results.json)
checks actual forward application, exact reverse restoration and exact
reapplication over all 1752 then-intended files, including tracked files absent
from a diff. The standalone editor proposal changes 19 paths and adds one file;
the four earlier proposals plus the alternative compound editor delta change 47
paths and add eight files. Both resulting trees pass all 56 application
conformance tests and Clippy. These are bounded regression checks for this new
conversion API; they do not replace earlier full proposal qualification or
constitute approval of any of the six pending contract scopes.

The initial consultation's P1 false descriptor premise was reported and repaired
before production implementation. Its focused reread accepted the corrected
law. The final bounded code review found no actionable defects. Only test source
packaging changed afterward: the production five-file delta remains byte-identical
to that reviewed artifact. The final complete gate uses the repaired conformance
file arrangement. Reviews use the established fresh same-family branch-only
waiver because Claude quota and Gemini client/auth remain unavailable; this
cannot qualify a merge or release.

The checked target relations are real canonical map/sample references, but the
host-supplied source-library declarations remain trusted context. A selected-ID
snapshot and `load_sample_data` witness do not certify original external PCM
provenance. Full ModuleState/library orchestration, all saved performance and
P07 fidelity, the outstanding ownership/reference map, and remaining sampler
service/aggregate failure obligations remain open. Unassigned empty maps are
qualified authoring data here, without a new runtime playback claim. No phase
exit criterion was checked, and no persisted model or shipping edge changed.
