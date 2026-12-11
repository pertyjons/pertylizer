# Phase 10D production archive dependency proposal

Status: Approved by the maintainer on 2026-11-11. The approved dependency change
and codec promotion are implemented and qualified in the worktree.

The maintainer explicitly approved all three dependency/format requests, including
the exact three production dependency edges below. The archive promotion passes
independent review repairs and the complete repository gate. Application
integration and format V3 recovery implementation remain separate work.

## Requested change

Add three normal dependency edges to `synth_project_v2`, using versions already
present in Cargo.lock and the qualified native archive development host:

| Dependency | Declaration | Purpose |
|---|---|---|
| zip | Workspace 8.6.0, default features off, deflate enabled | Deterministic native ZIP writing and pinned metadata validators |
| flate2 | 1.1.9, default features off, zlib-rs enabled | Lazy bounded raw DEFLATE decoding with exact compressed-stream closure |
| crc32fast | 1.5.0 | ZIP member CRC verification and Unicode Path override checks |

The [exact proposed manifest patch](reviews/phase-10d-production-archive-dependencies.patch)
records the approved declarations, now applied with the codec promotion. These
declarations introduce no V1 engine/module dependency and no system-library
backend. Moving the codec into the model does not introduce an application-to-model
shipping edge; product handler integration needs its own explicit decision.

On 2026-12-11 the maintainer approved ZIP 9.9.0 for V2 and retained ZIP
8.6.0 for V1 reading. The model's tests use the shipping V1 reader as their
oracle. Before it can dispatch a legacy archive, the bounded V2 reader checks
NTFS and timestamp metadata with ZIP 9 under the V1 acceptance rules. Tests
compare those cases with ZIP 8 on identical archive bytes. Both versions are pinned because changing the ZIP parser can change
which project an ambiguous legacy archive selects. The import bridge calls the
model and has no direct ZIP dependency.

The maintainer also approved flate2 1.1.11, crc32fast 1.5.6, getrandom 0.4.4,
serde 1.0.230 and sha2 0.11.3. The old and new serde pins produced identical
tagged-tuning digests across all eight JSON feature unions. The table above
records the original qualification. See the [current model manifest](../../crates/synth_project_v2/Cargo.toml).

## Existing implementation and evidence

The [native archive development host](../../crates/pertylizer/tests/native_archive.rs)
originally supplied the bounded directory reader, member decoding, strict native
dispatch and deterministic writer. That implementation and its 25 current
controls now live in `synth_project_v2::archive`; the application test consumes
the public production API. The [work record](phase-10d-work.md#native-archive-development-host)
links the original four independent reviews, historical twenty-four-test
checkpoint and complete-repository quality receipt. Production placement uses that implementation and keeps those
controls running against the promoted code; it does not create a second codec.

All 25 promoted archive controls pass with
`cargo test -p synth_project_v2 --lib archive::`; the application public-API
consumer passes with `cargo test -p pertylizer --no-default-features --test native_archive`.
The [complete receipt](reviews/phase-10d-production-archive-quality-result.txt)
records all 32 commands passing without warnings or errors. Independent review
findings are repaired; the work record retains both reads and final status-only
author audit. Atomic saving, protected application opening, recovery and full
Phase 10D delivery remain due.

## Why approval is required

[AGENTS.md](../../AGENTS.md) reserves shipping dependency edges for specific
approval. The general instruction to implement Phase 10D and the standing code
API-break approval do not name these three edges. The maintainer supplied that specific approval on 2026-11-11; earlier work-record
entries describing this request as pending are historical.
