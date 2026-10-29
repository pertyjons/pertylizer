# Phase 10B flat lowering tables

Status: final core/release/MSRV gates and fresh design/code/evidence reads pass
under the documented same-family waivers, 2026-10-29. No phase exit.

Twelve flat arrays now have checked metadata bounds and fallible exact backing:
parameter targets/addresses, tap targets/addresses, note targets/addresses,
instance/sum groups, walk order, arena tapped indices and authored/nonvoice state
rows. The first eight are reserved before walking, followed by the walk-order
array. Tapped indices are prepared before arena assignment; state rows follow
its private assignment/rewrite. The ten retained Vecs move into the plan, while
walk order and tapped indices remain lowering scratch. No scoped push, sort or
handoff grows or shrinks a backing.

Writable control rows multiply by runtime instances; their addresses do not.
Static tap declarations multiply by instances for targets and remain one address
each. Playable note targets/addresses are bounded once per authored descriptor.
Descriptor-bearing nodes bound authored state rows, with a separate nonvoice
subset. Node count bounds validated walk order. Every count conversion, sum,
product, layout and byte sum is checked, with LoweringTables layout errors rather
than saturated physical arithmetic. Scripts use borrowed dynamic descriptors;
taps retain the old static declaration rule. Payload/report arithmetic and all
serialized meanings remain unchanged.

Instance-group capacity sums authored voice descriptors, all nonzero latency
edge-compensation entries and voice-boundary sum sources. A compensated voice
edge contributes at most one first group, not one per runtime instance. The sum
source count separately bounds sum groups. These are conservative when an edge
is nonvoice or a single nonstealing voice needs no sum. The positive three-voice
fixture has seven authored voice groups, one compensation group and one boundary
sum, plus three tap rows, one tap address and one note target. One-voice controls
positively retain unused instance/sum capacity and charge it.

BindingTableShape and LoweringTableShape keep counts typed; the checked quote
covers all twelve capacities together conservatively, and the ten retained
capacities separately. Stack headers, allocator overhead/RSS, source IR, existing
lookup/analysis, schedule/nested storage and renderer/shared/native grants remain
separate. In particular, state construction now borrows scalar NodeBindings via
an allocation-free sorted entries iterator. That lookup backing overlaps both
state arrays until lowering returns and remains charged by LoweringLookup's live
quote; it is excluded from this tables quote. The old consuming iterator remains
test-only for the frozen oracles. Stored IDs/slot values and record layouts are
unchanged; sorted position never supplies a state identity.

Walk order retains the old stable source-first then nonsource filtering and
source-prefix count. Tapped indices keep the existing arena-internal usize
representation and original tap order. Authored rows retain ascending unique
NodeId order using a nonallocating unstable sort, followed by the old nonvoice
filter order. The complete 105cecbb parent order, tapped-index and state-collection
blocks are frozen separately with argument/return wrappers and a return-type
alias only; AST extraction and whitespace-normalized mechanical comparison check
all three bodies. The 896a10d7 full lowerer separately retains all twelve old
algorithms for complete plan/first-fault/warning parity. It calls no new table
factory/helper or borrowed entries iterator.

A distinct LoweringTables stage preserves earlier fault counters. New storage
failures propagate through the existing lower-error fallback, which rebuilds
preflight findings and chooses an earlier applicable preflight refusal before the
storage error. Controls pass that earlier admission and positively retain the
typed storage cause, including after a node has failed. The first nine positive
reservations precede the walk. Suffix rank 9 precedes arena assignment; ranks
10/11 follow private arena assignment/rewrite. All return the estimated preflight
because no completed Lowered/exact report was returned. These last ranks do not
prove that the arena never ran. Positive baseline conversions plus suffix faults
witness conversion-warning cleanup; prefix absence does not. Cold destruction
leaves no retained partial bytes.

Five controls cover:

- parent helper values/order/source count, allocation-free quotes/borrowed entries,
  actual construction peak and ten retained capacities, including unused groups;
- all twelve positive reservation roles in sticky/one-shot modes through first
  success, with explicit voice compensation, sum, tap and note presence;
- complete plan/first-fault/warning parity for three/one/zero declared voices,
  stealing, reversed nodes/cables, Script metadata, a Global monitor and an
  oversized envelope; valid fixtures compare finite offline bits, and the ungated
  Global monitor positively emits nonzero samples; faulted plans never render;
- real compiler refusal/first-success parity, matching estimated findings, typed
  error precedence despite an earlier envelope preparation error, suffix cleanup
  and zero retained partial ownership;
- empty initial backing, ten count-field layout overflows, checked count
  sum/product overflow and typed capacity refusal from an undersized factory.

The initial structural rewrite mistakenly applied UTF-8 byte offsets as character
indices and temporarily failed parsing. Only the author's compile.rs edits were
rebuilt from the clean 105cecbb base, then ten scoped pushes were reapplied with
exact byte-slice guards. Initial fixture layouts also narrowed Stereo into Mono
and used a forbidden Voice Mix. The final fixture puts the Mono amplifier/monitor
before stereo latency branches and joins them through a valid external-detector
Voice compressor. No production rule was weakened. A test-oracle return-type
alias resolves the initial type-complexity warning without a Clippy exception.

All 19 final core commands and three release/MSRV controls pass on the same six
frozen Rust source hashes after the explicit numerical finiteness assertions.
Default engine tests have 1239 passed/1 ignored; the mixed library has 1384
passed/2 ignored. Ignored names/reasons match the preceding committed component.
Release and MSRV filters each run all five controls. Superseded pre-repair passes
and the intervening missing-pending-link documentation failure remain recorded;
neither substitutes for the final numerical witness.

Artifacts: [quality results](phase-10b-lowering-tables-quality-results.json),
[design read](phase-10b-lowering-tables-design-review.txt),
[ownership read](phase-10b-lowering-tables-design-focused-review.txt),
[code read](phase-10b-lowering-tables-code-review.txt),
[final evidence read](phase-10b-lowering-tables-evidence-review.txt) and
[document gate](phase-10b-lowering-tables-document-gate.json).

The author framed falsifiers before implementation. Fresh design, focused lookup-
ownership extension and code reads report no concrete blockers/defects. The
design reader's preflight-precedence note is tested through the real compiler,
without changing that existing refusal policy. Claude's recorded October29 weekly
quota remains unavailable before November2; the user authorized fresh GPT-6.1
Terra fallback and prohibited Gemini/agy. These reads use same-family waivers,
not qualifying different-family independence. The initial evidence read found
that bit equality/nonzero did not establish numerical finiteness; NaN can satisfy
nonzero. Explicit finiteness assertions now preserve the intended criterion.
The focused final evidence read confirms the numerical finding is resolved and
reports no remaining concrete defect. The waivers cannot qualify a merge or
release.

This bounds the stated arrays and fixtures, not complete native/application
fidelity. Remaining schedule ops/prepared nodes/timings/widths, voice/aligned and
other nested port/modulation arrays, warnings, renderer/shared/nested custody and
whole compiler/native grants plus every other 10B obligation remain open.
Finish all 10B, then stop before 10C-E.
