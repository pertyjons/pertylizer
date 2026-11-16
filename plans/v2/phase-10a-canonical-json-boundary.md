# Canonical JSON admission boundary

Status: implemented and verified for the current audited closure. This does not define the Phase10D native file or
ZIP envelope, enable a shipping reader, or approve any pending model break.

## Problem and selected contract

Derived Serde named structs and named enum payloads accept positional JSON arrays.
The current ProjectCandidate surface therefore has an unqualified shape escape,
including a custom raw NoteGridNode configuration decoder. Generic DTO Serde
traits alone are not a closed untrusted JSON admission boundary. Ordinary
serialization already emits named objects. Retain existing object field names,
scalar meanings, IDs, schema versions and the separate six pending approvals.

Add one explicit off-thread canonical JSON admission API that returns a validated
ProjectDocument only after candidate decoding and existing whole-root/asset
validation. Input is canonical candidate JSON text, not a legacy project, a
native file envelope or an asset loader. The caller supplies its captured asset
bank and typed byte/depth admission limits. This API adds no engine/GUI dependency,
performs no file I/O and owns no allocation/publication capability.

A strict Serde deserializer adapter requires maps for named structs and named enum
payloads, while retaining legitimate arrays/vectors, fixed arrays, tuple/newtype
representations, tagged enums and scalars. All visitor/access/seed paths recurse
through the adapter, including Option, newtype, sequence, map and enum payloads.
For this audited candidate type closure, deserialize_any may admit maps and
scalar leaves but rejects sequences. The three current internally tagged enums
(ScaleInterval, TuningSelection, SampleOrigin) buffer through TaggedContentVisitor
and can otherwise accept arrays such as ["ratio", 2, 1] or ["project_default"].
Their current payloads are scalar/nullable scalar fields; no legitimate current
array uses deserialize_any. Legitimate vectors, fixed arrays and tuples use their
typed seq/tuple entry points, which remain accepted. The pending editor scope
likewise has scalar ID payloads. This is an explicit audited-closure policy,
not a claim about arbitrary custom/untagged Serde types or future vocabularies.
Future fields that buffer compound payloads require renewed closure/witness
review. There is no parallel field/type schema, generic Value normalization or
string-to-number rewrite. Actual DTO deserializers retain unknown/missing/type/enum checks,
exact numeric-token validation, checked newtypes and reference validation.

An independent raw JSON preflight detects duplicate keys in every source object,
including escaped-equivalent names, before any map can erase them. It counts
container nesting explicitly (root container depth one; scalar leaves add no
container depth), and admits the source byte length before field allocation.
The original 10A delivery capped the trusted depth profile at 64. Phase 10D raises
the shared profile maximum to 128 for FORMAT-INV-005; the native envelope itself
uses one level. This is an admission ceiling, not a promise that arbitrary
128-level input matches the closed schema or every nested Serde decoder's limits.
It checks depth before its own recursive container traversal; raw token capture
is admitted by the outer byte bound. It must walk validated raw lexemes rather than deserialize numeric leaves as
f64: a zero scalar with a huge exponent is accepted by the existing exact scalar
law, while nonzero overflow/underflow is rejected there. Do not silently narrow
that law in an admission prepass. Strings, even script-like or brace-containing
text, remain inert leaves. Limits bound source size/nesting; they are not a
compiler heap/time/resource-budget claim.

NoteGridNode reparses its boxed raw configuration to retain node-qualified
errors and exact scalars. That nested structural decode must use the same strict
adapter, or it can bypass root admission. Audit every compound raw reparse site
in the canonical type closure; leaf numeric raw readers keep their actual token
checks. Rejecting positional configuration payloads is a shape bug fix against
named-object authoring data, with no serialized valid-object reinterpretation.
The generic DTO traits remain available to internal typed callers; only the new
explicit boundary is qualified for untrusted canonical JSON admission. It must
not claim all arbitrary generic Serde inputs receive this policy.

## Falsifiers, evidence and stopping rule

A named struct or named payload admits a positional array through the explicit
boundary; a duplicate object key survives; a raw nested configuration escapes;
an allowed object/array/scalar encoding changes meaning; an exact numeric lexeme
is normalized or spuriously refused; byte/depth admission occurs too late; a
foreign/missing reference or asset reaches ProjectDocument; or decode/failure
changes a captured live owner. Each blocks acceptance. Optional error wording
and formatting do not, provided object paths and actual errors stay available.

Use populated whole-document fixtures and all declared native/Note/Mod component
vocabularies. Observe actual old acceptance controls, valid serialize/reload and
canonical-byte stability, named-struct/payload sequence mutations, duplicate/
escaped-key mutations, required/unknown/type controls, exact scalar/identity/
seed tokens, fixed arrays/nullable values, compound raw reparse cases, exact
byte/depth limits, invalid references/assets and live publication atomicity.
Extend the independent normal-dependency serialization consumer so it exercises
the real public boundary without development engine or GUI oracles. Check the
pending model compositions without applying their breaks to Main.

The adapter/raw-reparse asymmetry requires a bounded design consultation before
building. The reader inspects this authored frame and existing implementations;
it does not author the constraints. Review final code/evidence, run the complete
repository gate and the affected composition gates. No phase exit follows from
this boundary alone; the full work list, field mapping, reference and sampler/
service obligations remain required.


## Implementation and evidence

The [quality record](reviews/phase-10a-canonical-json-quality-results.json)
qualifies ProjectDocument::decode_json against actual DTO dispatch and whole-root
validation. It returns no live owner or publication capability. Seven new tests
in the independent normal-dependency consumer exercise all twenty-one native
kinds, hidden Control Scripts, named authoring objects, fixed/variable arrays,
nullable fields, inert malformed script text, assets and references. They mutate
331 populated object positions into arrays and inject duplicate keys at all 331
positions. Escaped-equivalent key controls also refuse. The Main fixture has
container depth fourteen and 18,673 source bytes; exact byte/depth boundaries pass
and their immediately smaller limits refuse.

Raw zero scalars with enormous positive or negative exponents pass their existing
law without a numeric preflight conversion. Nonzero underflow/overflow and exact
normalized-channel bounds refuse. Signed transpose zero and maximum u64 seed/
high-water strings survive. A positive master-headroom control preserves that
separate gain law; the initial test wrongly treated it as a normalized fader and
was corrected without changing production values. Root/asset/reference failure
leaves the actual captured owner unchanged; successful admission still requires
an explicit prepare/commit before the live document changes.

The existing complete Note Grid fixture now crosses the public boundary with
all twelve configurations and wider-than-initial-V1 Chord/custom-Arp vectors.
One new internal adapter test constructs all six standalone Mod Grid kinds and
rejects their named-object sequence mutations. This is a local component shape
control, not Mod Grid root, binding or execution qualification. The central
boundary test requires all seven new normal-consumer witnesses to execute.
The ordinary Main normal consumer now executes twenty-six tests; the isolated
editor and full-proposal compositions additionally retain their existing
editor/parameter witnesses.

Four preimplementation probe tests actually observed six examples of the old
sequence escape, including three internally tagged enums. The initial design
reader caught that TaggedContentVisitor bypassed struct-only enforcement. That
finding was reported before repair; the focused reread accepts deserialize_any
sequence refusal for the audited scalar-payload closure while typed seq/tuple
methods retain legitimate arrays. Compound raw Note Grid reparsing uses the same
strict adapter. Generic DTO Serde remains deliberately outside the new admission
policy; no arbitrary custom/untagged-type guarantee is made. Future compound
Content-buffered fields require renewed closure review.

All thirty-two Main commands and thirteen commands per two isolated model
compositions finish at exit zero without warnings. Their frozen changed Rust
source sets contain 128, 137 and 151 paths respectively, with sixty-six other
input hashes each. All pending proposal patches apply unchanged without conflicts.
The private test module and required witness rows were moved mechanically to
preserve existing editor/Parameter patch contexts; names/counts and behavior were
self-audited. Design, focused-design and code reviews use the named fresh-context
same-family branch waiver because qualifying readers are unavailable; this never
qualifies a merge or release. The code-review prompt miscounted Note kinds as
eleven; the actual twelve-case fixture and reporting are checked explicitly.

This adds no dependency, unsafe code, shipping reader/renderer or native/legacy
file envelope. Six earlier approval scopes remain separate and unapproved. It
does not complete the V1 ownership/value/reference ledger or patch/group/root
conversion, nor native/derived owner/voice, saved-source/performance and remaining
sampler/service lifetime obligations. Five master criteria remain checked and
three open. Changes remain uncommitted.
