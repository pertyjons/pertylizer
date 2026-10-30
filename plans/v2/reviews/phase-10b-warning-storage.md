# Phase 10B compiler warning storage

Status: final core/release/MSRV gates and fresh initial/focused design, code and
evidence reads pass under the documented same-family waivers, 2026-10-30. No phase exit.

One exact, fallible warning array now covers the compiler and its returned
outcome. Its checked metadata bound counts all Script programs, authored output
nodes, conservative conversion sites, advisory report fields and one internal
clear warning when internal producers exist. Each input declaration occurrence
pays for widening in both compensation prepass and ordinary resolution, times
target instances; feedback tail widening pays separately. Descriptorless output
edges conservatively pay two copies. The count includes duplicate declarations
and indices beyond MAX_INPUTS. Invalid unknown targets are not lowered because
structural validation refuses them. Counting and layout/byte arithmetic allocate
nothing and execute no DSP. The profile-independent advisory spare means even
an empty graph can reserve warning capacity. Explicit zero-entry quotes remain
zero-allocation.

Construction and retained backing bounds cover the full array capacity for one
outcome, including unused spare. CompileWarning remains Copy, with no owned
nested payload. Headers, the inline failure marker, allocator overhead/RSS and
all other compiler/plan owners remain separate. The unused CompileOutcome Clone
implementation is removed, avoiding an implicit infallible warning copy. This
is a clean break at the explicitly unstable Rust API; warning/report/plan getter
shapes remain unchanged, and normal Debug still renders a plain warning list.
No persisted meaning, serialization, protocol schema, shipping dependency or
unsafe code changed.

Warnings handles quote, allocation and capacity failure explicitly. It destroys
partial backing cold and retains the first typed cause with an inline
WarningStorageUnavailable marker. Later emission, extend and retain cannot
erase it or allocate replacement storage. The public warning slice announces
that details are incomplete. Emission deliberately returns unit because its
error is retained in this owner; it does not discard a Result. A single private
CompileOutcome constructor preserves an error already established by the
executed compile path, but destroys an otherwise successful private plan and
returns the storage error if warning collection failed. No incomplete collection
can yield an admitted outcome through plan or into_plan.

Factory failure is checked after required validation, path/report preparation
and preflight refusal selection, before sampler-bank reservation, plan identity
issuance or node preparation. Already established errors keep priority with the
collection marker visible. Storage failure takes priority over node faults and
exact-report limits that would require lowering to discover. This differs from
later capacity failure, which may continue private cold work before the outcome
constructor vetoes success. Both retain a ResourceReport; the early check returns
the estimate. HOST-INV-006 and every HOST-INV-015 continuation/detail promise now
state this exception. Advisory exceedance itself still never enforces admission;
independent diagnostic backing failure is a separate cause.

A private collector trait adapts emission helpers. Production has only the
bounded owner implementation; test-only Vec emission supports the unchanged
reference algorithms and existing isolated helper comparisons. The complete
c8b2a44a compiler, field scan and post-lowering warning functions are frozen with
checked AST byte extraction and complete-body mechanical comparison. Their
local Vec outcome, function name/visibility and old-lowerer/module imports are
declared adapters. The complete existing old lowerer and old Lowering helpers
remain byte-for-byte unchanged. The compiler reference never uses the new
collector, counting or failure policy.

Seven controls cover:

- allocation-free quotes, actual single-array construction/retained capacity,
  spare backing, allocation-free emission/cleanup and zero cold retained bytes;
- sticky capacity failure, visible inline cause, discarded partial backing and
  resistance to cleanup or replacement by a later failure;
- whole parent reports, warning order/multiplicity, first errors, plans, Debug
  and finite bit parity, positively exercising all five ordinary warning classes;
- the one positive factory refusal rank in sticky/one-shot modes through first
  success, real compiler issue counters, known structural/preflight error
  priority, and storage precedence over unexamined node and exact-scratch faults;
- public outcome success veto after a later capacity failure, preserved known
  primary errors and cold destruction of the private successful candidate;
- unchanged warning cleanup/reports for Report, Lowering and Finalization
  failures; and zero/overflow arithmetic, layout and explicit failure markers.

The producer inventory is exhaustive over warning variants and checks the
current advisory field set. The internal-clear witness is admitted without
Scripts or independent authored sources, then renders through the actual mixed
owner because the ordinary offline helper refuses producer programs. It emits
nonzero finite samples matching the parent; other admitted fixtures use the
ordinary offline path, including a positive Global monitor. Faulted plans never
render. Initial fixture setup accidentally combined Scripts with internal
producers, then used the unsupported ordinary offline path and retained an
independent authored-source declaration. The final witness respects all three
existing rules; no production rule was weakened. Initial imports and a
redundant Copy clone were also corrected before final gates.

All 19 core commands and three release/MSRV controls pass on the same eight
Rust source hashes without warnings or errors. Default engine tests have 1264
passed/1 ignored; the mixed library has 1409 passed/2 ignored. Complete ignored
rows/reasons match the preceding input-work component. Release and MSRV filters
each run all seven new controls, including the mixed-owner producer render.

Artifacts: [quality results](phase-10b-warning-storage-quality-results.json),
[initial design finding](phase-10b-warning-storage-design-initial-review.txt),
[focused design read](phase-10b-warning-storage-design-focused-review.txt) and
[code read](phase-10b-warning-storage-code-review.txt),
[final evidence read](phase-10b-warning-storage-evidence-review.txt) and
[document gate](phase-10b-warning-storage-document-gate.json).

The author framed falsifiers before implementation. Initial design review found
a broad priority overclaim and a missing HOST-INV-015 exception. The author
revised the frame to distinguish already established errors from unexamined
later errors and clarified every affected advisory promise. Focused design
review reports those issues resolved and requires executable producer/field
inventory checks, now present. Fresh code/semantic review found no concrete
blocking defect, contradiction or contract hole. Final evidence review found no
concrete blocker after verifying source/log hashes, recorded results, ignored
rows, parent extraction bytes and unchanged lowerer files. The reader did not
rerun expensive gates or independently reproduce the normalized full-body oracle
comparison recorded by the author audit.
Claude's recorded October 29 weekly quota remains unavailable before November 2;
the user authorized fresh GPT-6.1 Terra fallback and prohibited Gemini/agy.
These reads use same-family waivers, not qualifying different-family
independence, and cannot qualify a merge or release.

Other compiler/renderer/shared/nested custody, whole native grants and every
unfinished 10B obligation remain open. Finish all 10B, then stop before 10C-E.
