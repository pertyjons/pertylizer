# Phase 10B portable Script lexer storage

Status: checked lexer component and resource-error conduit under fresh-reader
waiver, 2026-10-28. No phase exit.

The real lexer now runs one state machine with two explicit storage policies.
Host lex/parse/compile retain their growing allocations and infallible public
return types. Their policy has Infallible errors, discharged by exhaustive
matching rather than a panic or ignored Result. The native portable lexer
reserves fixed fallible token/diagnostic arrays and constructs owned token and
message strings fallibly with exact grants. Inserts cannot grow these backings.
The lexical grammar, token kinds/values/spans, collected messages and order,
EOF/separator rules and UTF-8 advancement remain unchanged.

PortableLexStorageQuote computes checked actual Layouts without lexing or
allocating. For source byte length N within the existing cap, it counts N+1 Token slots (including
EOF), N Diagnostic slots, N token-text bytes and N times the longest lexical
message in message bytes. Token strings cover disjoint source ranges; this
string grammar has no escape decoding. Every non-EOF token and every error
consumes source bytes. The longest current message is 27 bytes, derived directly
from its spelling and guarded before message construction. The quote includes
String headers in Token/Diagnostic layouts and their separate backing bytes.
It covers lexer construction/output, not subsequent parser growth of the vectors.

Lexical resource failures now propagate distinctly through parse_bounded_note,
compile_note_portable and canonical NoteScriptError::Storage. The portable Rust
API returns Result cleanly; all repository consumers are updated. Ordinary bad
source still yields its original program/diagnostic tuple inside Ok. FP refusal
still precedes oversize checking, and oversized native source refuses before
lexing. No grammar, persisted meaning, shipping manifest/dependency edge or
unsafe code changes. Parser/AST/compiler tables and later diagnostic/program/
cache ownership remain unbounded by this quote and still need implementation.
RegisterFile's existing inline state is unchanged; no whole VM/retention claim
is made. This is not the complete native compiler grant.

Five new language tests compare full Host/native lexical outputs with the frozen
d1b47aeb lexer across all ASCII bytes, token/operator/keyword/comment/separator/
string/numeric/UTF-8 families and maximum-sized valid/malformed sources. Numeric
bits, spans, message order, grants and text bounds are checked. Faults exercise
actual vector/text reservation, layout, over-grant, full insertion and scanner
storage policy, plus the compiler parser seam. Two canonical tests measure actual
lexer allocation/output capacities with the existing project allocation-counter
dependency and check resource classification at the canonical compile seam.
No new dependency is added. Existing formatter, Host compiler, portable math,
FP-mode and bounded-stack tests remain required and pass.

The frozen lexer keeps its original growing implementation; no changed lexical
method acts as its own oracle. The audit compares the frozen bodies exactly
after whitespace and a visibility/import adaptation. Parser implementation and
the compiler construction/run body are unchanged; only their caller/profile/
Result seams change. Token/Span/Diagnostic types are shared and unchanged.
Initial comparisons caught the longest-message count; that count was repaired
before final code review and the final gate.

The [quality receipt](phase-10b-script-lexer-quality-results.json) retains all
19 successful final core gate commands, hashes for eleven Rust paths, log hashes,
package-qualified summaries, oracle audit and reader provenance. synth_script
has 157 passing library tests and synth_project_v2 has 144; the existing six
portable integration tests pass too. The final gate has no warnings/errors.
No source repair followed final code review. No feature, dependency, build
configuration or phase-exit change calls for the additional complete-gate matrix.
The [document gate](phase-10b-script-lexer-document-gate.json) checks the three
final Markdown documents separately. Command times are not performance data.

The [design read](phase-10b-script-lexer-design-review.txt) found no blocking
defect or unresolved asymmetry; the
[code read](phase-10b-script-lexer-code-review.txt) found no defect. Readers
performed their own reads without edits, tests, delegation or synth MCP. Their
configured model was gpt-6.1-terra with fresh context; no independently attested
provider metadata is claimed. Completed tool FINAL_ANSWERs have no numeric CLI
exit code. These are fresh same-family reviews under AGENTS.md's approved waiver,
not different-family independent reviews. The
[restricted Claude attempt](phase-10b-script-lexer-claude-unavailable.txt)
terminated with exit 1 because OAuth expired and could not be refreshed. The user
selected Terra fallback and prohibited Gemini/agy. No merge or release is
performed. Full compiler/native admission, combined-host/private PCM evidence,
recording replace/recovery, job consumers, adapters and all 10C–10E work remain
required under the full Phase 10 objective.
