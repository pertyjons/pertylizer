# Phase 10B borrowed compiler metadata

Status: checked compiler metadata component under fresh-reader waiver, 2026-10-29.
No phase exit.

Native NodeDescriptor now borrows the existing immutable declaration's ports and
controls instead of copying both into temporary Vecs. Copy/accumulate operations
borrow fixed port tables, and the output boundary carries one inline stream-shaped
port. Kernel, in-place and note-control fields retain their meaning. Descriptor
views borrow their program/declaration for their entire lifetime and own no heap
backing. The public owned port-discovery APIs keep returning equivalent Vecs;
only their explicit collection owns port backing.

Script descriptors generate output first and signal input records in original
filtered input order. Separate raw-input and emitted-signal cursors avoid repeated
nth scans. Non-signal inputs do not consume port numbers. Controls generate from
parameter order with the existing installed initial value, modulation, smoothing,
rate and index-conversion laws. Creation counts signals with one linear read;
one traversal scans the input at most once again. No CPU improvement claim is
made. Value iterators expose exact remaining length and fused completion without
allocation, program execution, asset leasing or identity issuance.

Compiler metadata, Script binding validation and logical output lookup use these
borrowed views. The validation index retains an outer Vec of views; it no longer
owns a Vec per node's ports. Its view headers and remaining index/maps/adjacency,
compiler/plan/latency/arena/preparation/report/producer buffers still require their
own complete storage counting and reservation. Inline view headers can differ in
size from the old Vec headers. No total compiler peak or full native runtime grant
is inferred from eliminating these transient metadata buffers. Public installed
Script discovery still distinguishes declaration default from installed initial.

Four new library tests compare all native kinds and inserted copy/accumulate/
latency descriptors against frozen parent producers, plus compiled Control,
mono/stereo Audio and Note Script descriptors. Installed initial values are
exercised separately. Metadata-only generated input fixtures interleave signal,
audio, local, constant and cadence inputs for six sizes through 1024 groups;
they compare full values/order, filtered numbering and iterator completion and
inspect cursor progress. These synthetic input arrays are descriptor witnesses,
not executable modified Script programs. Actual compiled signal/audio binding
validation independently exercises the real borrowed lookup path. Existing safe
library allocation guards measure zero allocation/deallocation events for reads,
iteration and descriptor cloning. Two public integration tests independently
measure zero allocations/bytes for installed Script parameter discovery and
native/Script logical output success/domain/port refusal. Owned public port
results are checked outside the zero-allocation region.

Frozen 10f5d043 native declaration/descriptor/public-port/copy/accumulate/latency
producers and the Script descriptor body match their parent after canonical
rustfmt and declared imports/caller/owned-record name adapters. Original Vecs,
loops, defaults and conversion fallback laws remain in the oracle. Shared native
declaration constants and immutable Script program data are not copied into a
second semantic model. The current production diff leaves declaration tables
and Script parameter_initial unchanged. Complete workspace tests retain their
existing graph, binding, installed-value, scheduling and audio expectations;
this is not a frozen duplicate of the entire Core compiler.

The [quality receipt](phase-10b-descriptor-storage-quality-results.json) retains
all 19 successful final core commands, twelve Rust source hashes, log hashes, supplemental
runs and frozen-parent audit. Default engine library: 1167 passing tests and one
pre-existing ignored test. Both public metadata storage tests and all 18 boundary
tests pass. Native source integration remains 121 passing by default and 127 in
mixed mode. The additional targeted run covers graph validation, registry shape,
Script execution/initial values and logical source/node mapping. The gate has no
warnings/errors and includes simulator evidence. The final
[document gate](phase-10b-descriptor-storage-document-gate.json) checks all three
final Markdown documents and documentation-checker tests. This component does not
trigger the additional complete repository configuration/MSRV matrix.

The restricted Claude [attempt](phase-10b-descriptor-storage-claude-unavailable.txt)
terminated with exit 1 at its five-hour usage limit before the announced reset.
The user-authorized fresh configured gpt-6.1-terra
[code/method read](phase-10b-descriptor-storage-code-review.txt) found no concrete
defects. It did not author the frame, edit, test, delegate or use synth. Under
AGENTS.md this is the same-family review waiver, not a qualifying different-family
independent review. No independently attested provider metadata is claimed.
Initial fixture repairs used the actual parameter-history and canonical-identity
APIs. A later existing registry scan encountered a new cfg(test) declaration
before production code; moving test modules after production preserves its exact
rules and count. That test-layout repair uses author audit and affected checks;
final source hashes and core verification include it. No Clippy allowance.

Complete compiler counting/reservation and native grant, combined-host/private PCM
qualification, remaining recording replace/recovery, jobs/adapters and all other
10B obligations remain required. The user narrowed this session to completing
10B and stopping; 10C–10E wait. No feature, dependency, build configuration,
persisted/wire meaning, unsafe code, merge or release change.
