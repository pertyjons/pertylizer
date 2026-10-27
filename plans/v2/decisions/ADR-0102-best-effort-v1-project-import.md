# ADR-0102: Best-Effort V1 Project Import into Native V2

| Field | Value |
|---|---|
| ID | ADR-0102 |
| Status | Accepted |
| Phase | 10A/10D/12 |
| Created | 2026-10-26 |
| Last reviewed | 2026-10-26 |
| Related | ADR-0101; STATE; FORMAT; PID; LOWER; APP-INV-003/005 |
| Supersedes | — |
| Superseded by | — |

## Durable boundary and readiness

On 2026-10-26 the user selected a separate V1-to-V2 importer, then confirmed:
"Ja precis, den skall importera efter bästa förmåga." The preceding instruction
permits clean Rust API breaks and simplification. This changes the import product
contract; recording it now prevents exact V1 execution from becoming a universal
prerequisite for the native V2 model.

## Verified premises and options

The [canonical crate](../../../crates/synth_project_v2/Cargo.toml) has no normal
V1 engine/sequencer dependency. The existing strict
[source importer](../../../crates/synth_project_v2/src/authoring/saved_legacy_project.rs)
requires host-supplied constructor, descriptor and effective-value contexts.
Those are actual required inputs today, not an implemented standalone converter.
Its development tests use V1 objects to qualify conversion. Native documents
have no such constructor callback requirement.

The alternatives are continuing strict source-behavior qualification for every
ordinary import, or converting best effort with explicit differences and losses.
The user selected the latter. Existing parity-test lowerers remain strict.

## Decision

V1 compatibility belongs to a one-way importer. Imported projects use native V2
schema, identity, ownership and execution rules. Native editing, saving and
rendering have no V1 project mirror, compatibility mode or V1 DSP fallback.
Best-effort conversion replaces the product's former strict ordinary-V1-import
policy; it is not a hidden fallback selected after a failed ordinary open.

Supported values, both track/instance gain stages, sends, graph ownership and
references transfer to their existing native fields. The converter cannot drop
a supported mapping merely because rendering is unqualified. Valid native
content with an unavailable execution law may open editing-only with diagnostics.
Unsupported content may be omitted or receive the declared value/default
normalizations below as approved on 2026-10-26,
with the deterministic policy below. This relaxes conversion completeness, not
the native schema or its supported ownership model.

### Decode, transfer and reporting policy

- Refuse an unsupported file discriminator/version, malformed JSON/container,
  duplicate field/key or exceeded trusted budget. Recognize V1 ProjectFile
  1.0 and 1.1 with their source-version-qualified catalogues; both occur in the
  bundled project corpus. No other version is guessed. Native V2 decoding
  remains strict and never uses these import exceptions.
- For a recognized V1 object, an unknown additive field is omitted with its
  exact source path and original value in the report. Unsupported object kinds
  are omitted together with their dependent references, each reported. No
  positional/name matching invents a replacement identity.
- Preserve every supported valid source value that the native schema can store,
  even if a native execution consumer is unavailable. Use the source decoder's
  numeric interpretation before checked native construction. Preserve an authored
  raw request when its native type explicitly represents it. Otherwise apply
  the source catalogue's documented setter/default/clamping law first, reporting
  each normalization, then validate the resulting native value. This source
  interpretation precedes the invalid-value rule below; it never changes a
  native type's invariant.
- For any still-invalid value leaf, required or optional, use a declared native
  default first, otherwise native absence when the field permits it; report the
  original value and replacement. No other approximation, nearest-module
  substitution or new clamp is allowed. Without a declared default or permitted
  absence, omit the smallest owning object and report each dependent omission.
  Invalid required identity, discriminator or topology structure instead omits
  that object, never fabricates an identity-dependent interpretation.
- A missing, corrupt or mismatched asset omits its owning asset-dependent source
  object and reports dependent omissions; it never substitutes same-named bytes.
  If no valid candidate can be constructed within trusted limits, fail rather
  than publish invalid references, fabricated sound or partial state.
- Classify known exact authored-value transfers separately from declared value/default normalizations,
  omissions and unqualified behavior. A mapping with no demonstrated execution
  equivalence reports unqualified behavior, once per affected capability/owner.
  Do not classify an unevidenced mapping as exact audio equivalence. The native
  importer produces no `Faithful` verdict or parity claim, even with zero losses.

Reports use typed dispositions, stable source paths, reasons and resulting
native IDs/fields where applicable. Defaults have a named source/native policy;
unknown fields and losses retain their original source values. Report-budget
exhaustion fails the import rather than truncating diagnostics. Identical source
and import policy produce identical content/dispositions modulo fresh identities.

Construct and validate one complete candidate before publication. Import commit
has Complete or None effect under APP-INV-003, independently of a conversion
report that can contain losses. No partial candidate or dangling dependency is
published. APP-INV-005 still governs runtime retirement and document opening.

Every V1 import, with or without reported loss, creates a new untitled unsaved
V2 document. No V1 source path becomes its save destination. Import never overwrites original files or preselects the V1 source as the
native save destination. A user may explicitly choose the original path in any
Save As/export operation, including the first, under ordinary host overwrite policy; that is separate authorization, never an
import side effect.

The report is separate immutable session/job data, available for inspection and
explicit export for the opened import lifetime. Native project saves do not
persist it, and reopening a native project does not recreate it. User-facing
import completion explains that distinction. The raw V1 source is retained by
the conversion result until its report is released; it is not a native project
mirror or runtime dependency.

### Standalone dependency boundary

The production converter uses a frozen, source-version-qualified data catalogue
of V1 defaults, parameter lookup/choice rules, setter/range/clamping laws and port
names. Generate/check every catalogue law against actual V1 constructor and
setter behavior in development tests; do not instantiate a
V1 engine or add a shipping V1 module dependency for conversion. Transcribed or
generated source knowledge is permitted only inside this importer, and its
source revision is recorded. Both 1.0 and 1.1 mean interpretation by that
pinned current V1 loader, which accepts both versions; this is not a historical
reconstruction of every earlier V1 release. LOWER's descriptor-derived parity rule continues
to govern the old lowerer; it does not prohibit this separate native importer.
This decision introduces no shipping dependency edge.

This product-policy change covers project import only. Standalone V1 patch and
group-template imports retain their existing strict policy until separately
changed; all routes still use native owner-qualified identity rules. Raw-source
omissions happen before the central native remapper; its refusal of unclassified
native owned/reference fields is unchanged.

Existing strict source-conformance APIs may remain development controls while
the best-effort product entry is implemented. They are not its final API or
acceptance policy. Their existing error results remain truthful.

## Phase ownership and acceptance

10A completes the native project schema, identity/reference traversal, native
saved-note ordering/timing/occurrence/source-bound contracts, and validation of
every enabled consumer. The original retained native capability/model scope
remains: a loss report cannot hide a missing native field for retained content.
Every V1 persisted field still receives one native destination or explicit
approved removal/deferred capability disposition in the ownership ledger.

10A does not complete the product V1 converter or prove whole-project V1 audio
parity. Its existing source adapters remain development evidence; their native
publication/copy/lifecycle controls still bind the consumers they enable.
Specifically V1-parity-only S007/P07 obligations are converter-difference tests
in 10D, not requirements to emulate V1 inside the native model. Native source
safety, stable identity, scheduling and real-time tests remain 10A obligations.
The complete gate and independent exit review still apply.

10D owns the standalone best-effort entry, source catalogue, packaged assets,
loss-report presentation/export and all bundled project conversions. Its corpus
is every repository-bundled V1 project plus a source-field/capability matrix:
all exact supported transfers survive; each unsupported/invalid case above
produces the prescribed report/refusal; every successful result validates and
round-trips as native V2. An empty conversion report never proves audio parity.
Frontend migration and cutover retain their existing phases.

## Falsifier and stopping rule

Silent loss or retargeting, an invalid candidate, inaccurate/truncated report,
unsupported version guessing, V1 source overwritten without explicit later
Save As/export authorization, V1 execution dependency on
native documents, weakened real-time rules or false parity claim blocks the
implementation. Optional compatibility detail does not.

## Specification update

On acceptance update STATE's conversion/lifecycle rules, FORMAT-INV-006 and its
failure/conformance clauses, PID-INV-003/005's source-versus-native and seed-fidelity scope distinctions,
LOWER's scope distinction, Phase 10A Work/exit and
Phase 10D converter/exit wording. APP's atomic-effect rules stay unchanged. Retain
historical evidence and accepted ADRs; current specifications state the new
coherent rule. No native format/version or existing V1 serialized meaning changes.
This does not authorize unsafe code or unrelated wire/protocol breaks.

## Review

Independent Claude semantic review found the initial specification conflicts and
missing policy boundaries. Two focused rereads resolved the ordinary-import,
atomic-effect, dependency, version, value-normalization, identity and phase-scope
findings. The final read accepted the repaired rules and required the catalogue
list/check to include setter/range/clamping laws. That declaration now matches
the reviewed decode precedence. Author audit checked the explicit fix and source
version counts; optional wording was clarified without changing the policy.
The integrated specification amendments receive a focused consistency read.

Acceptance records the user's product policy and its reviewed boundaries. It
claims neither an implemented best-effort product converter nor accepted 10A.
