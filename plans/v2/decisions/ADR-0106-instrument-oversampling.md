# ADR-0106: Instrument oversampling in Sound Core

| Field | Value |
|---|---|
| ID | ADR-0106 |
| Status | Accepted |
| Phase | 10D/11/12 |
| Created | 2026-12-10 |
| Last reviewed | 2026-12-10 |
| Related | ADR-0009, ADR-0033, ADR-0041, ADR-0104, P08-R001 |
| Supersedes | — |
| Superseded by | — |

## Decision

The maintainer approved this design for Stage 11 on 2026-12-10 after consultation
between Codex and agy. The per-instrument setting already exists in the [native document](../../../crates/synth_project_v2/src/document.rs). Voices on one instrument can benefit from oversampling while its
inserts and the rest of the mix run at the project rate. Keeping the boundary
at the voice sum gives all voices one shared output converter per channel.
P08-R001 remains open for implementation and qualification.

## Consequences and unresolved risk

The [render specification](../specs/spec-sound-core-render-contract.md#instrument-oversampling)
owns execution and qualification. This extends ADR-0041's interleaved region rule:
an island region holds factor × Q frames over one base quantum. The first
consumer supports audio leaving the voice sum. A shared control or gate cable
entering an oversampled voice graph therefore causes a named compilation refusal.
Coverage of saved patches at non-unity factors remains to be measured.

The first candidate uses 79 taps at 2× and an additional 27 taps for the 4×
cascade, with estimated group delays of 19 and 22 base frames respectively.
These estimates are design inputs. Qualification must establish the actual
coefficients, phase, latency, tail and storage before enabling the saved setting.

For this estimate, a symmetric L-tap stage has high-rate delay (L − 1)/2.
Selecting the last subframe of each pair yields (39 − 1)/2 = 19 base frames
at 2× and adds (13 − 1)/4 = 3 base frames for the outer stage at 4×.
