//! Lowering a song's arrangement into the events a V2 plan renders.
//!
//! # What a lowered note is
//!
//! A gate edge and the note's own two magnitudes: its saved pitch, moved by its placement's
//! transpose and validated as a `KeyIdentity`, and its saved velocity, revalidated as a
//! `NoteVelocity`. The engine resolves the key through the plan's prepared tuning and expands
//! the note-on to the control writes its scope declares.
//!
//! # Why the outcome is still not a parity claim
//!
//! V1 applies one saved velocity **twice** — `1 − sensitivity × (1 − velocity)` at the
//! envelope and an independent `velocity_to_amp` at the voice output — and V2 applies it as
//! one scale on the envelope. `SOUND-INV-021` puts that composition on Phase 6 and the work
//! list says closing `P03-R003` "does not decide Phase 6's tuning or expression-composition
//! model". So one [`LoweringReason::OwnedByLaterPhase`] is raised per lowering that places a
//! note, the outcome is [`Fidelity::UnsupportedScope`], and the A/B path refuses to compare it
//! for parity.
//!
//! # Why the tick mapping is direct, and why there is a test for it
//!
//! Both engines count 960 ticks to a quarter note — `synth_sequencer`'s `TICKS_PER_QUARTER`
//! and `synth_engine_v2::tempo::TICKS_PER_QUARTER`. So a saved tick is a V2 musical tick with
//! no conversion at all. That is a coincidence of two independent constants rather than a
//! contract between them, so a test asserts they are equal: if either moves, every position
//! this module computes moves with it and nothing else would notice.
//!
//! # Which notes sound, and where they end (Phase 9)
//!
//! A placement's onsets are `pattern_tick_at`'s: a length override clips the onsets past it,
//! and under `Repeat` plays further passes, each an occurrence of its own. V1's sequencer then
//! ties an onset to a held same-key note ending at its tick, and V1's polyphonic allocator lets
//! go of **every** held voice on a key at each release of it — so a later overlapping note of
//! one key ends at the earlier one's release, in V1 and here. `v1_voices` states both laws
//! and why the compiled stream's newest-first pairing is then exact; `tests/arrangement.rs`
//! holds them against V1's own sequencer and allocator. More voices held at once than the
//! instrument has are still refused, because V1 steals there.
//!
//! # What a lowered automation lane is (`P07-S002b`)
//!
//! V1 runs a placed pattern's lanes on every tick the placement is active, reading each lane
//! through `AutomationLane::value_at` at the placement's pattern tick, and emits the value as
//! a parameter event when it has moved by more than `AUTOMATION_DEDUP_THRESHOLD` since the
//! last one it emitted for that target. An instrument lane on a module parameter — the
//! filter's cutoff and resonance, the envelope's four — then resolves to the **first** module
//! of that type in the instrument's graph, in `ModuleId` order, and is denormalized through
//! that module's own descriptor before it lands as a transient override. Every one of those
//! steps is V1's own function here rather than a copy: the tick is `pattern_tick_at`'s, the
//! curve is `value_at`'s, the threshold is the sequencer's constant, the range is the
//! descriptor's `denormalize`, and the module is the lowest identity of its type.
//!
//! Each emission lowers to one `SetParameter` override write at the tick's plan position, on
//! the slot the control `P07-S002a` declared, in the control's own unit. The write is
//! composed through the slot — an authored base, this override, whatever modulation is in
//! force — under `SOUND-INV-023`, and a quantum-rate control reads it at the boundary that
//! follows, which is the per-quantum granularity the phase states. The writes count toward
//! the plan's compiled event share exactly as note edges do, through the same peak.
//!
//! V1 clears every transient override when the transport stops, and the offline renderers
//! stop it at the song's end before rendering a tail. So the tail hears the authored values,
//! and one further write per touched target restores the prepared base at the song's end.
//!
//! Two lanes writing one target at one sample are refused by name — the master plan's
//! multiple-writer rule in its strict form, while ADR-0012 stays `Proposed` for Phase 10.
//! Read structurally, as two lanes on one target whose active tick ranges intersect: every
//! sample in the intersection has two absolute writers, whatever their values.

use synth_core::{BipolarValue, ModuleDescriptor, ModuleType, NormalizedValue};
use synth_engine::instrument::InstrumentId;
use synth_engine::sequencer_engine::AUTOMATION_DEDUP_THRESHOLD;
use synth_engine_v2::ir::{NodeId, ParameterId, parameters};
use synth_engine_v2::offline::OfflineEvent;
use synth_engine_v2::plan::{CompiledPlan, ParameterSlot};
use synth_engine_v2::quantities::{
    CutoffFrequency, EventCount, HeldNoteCount, KeyIdentity, NormalizedLevel, NoteVelocity,
    ParameterValue, Resonance, SampleRate, Seconds,
};
use synth_engine_v2::schedule::CompiledPayload;
use synth_engine_v2::tempo::{Bpm as V2Bpm, MusicalTick, TempoChange as V2TempoChange, TempoMap};
use synth_engine_v2::time::{FrameCount, SampleTime};
use synth_sequencer::{
    AutoInstrumentParam, AutomationLane, AutomationTarget, GlobalParam, Pattern, PatternId,
    PatternPlacement, PlacementLoopMode, Song, Tick, TrackId, TrackParam,
};

use super::diagnostics::{Fidelity, LoweringDiagnostic, LoweringReason, ProjectSubject, Severity};
use super::identity::ResolvedIdentities;
use crate::patch::ModuleState;

/// A song's arrangement, lowered against one compiled plan.
#[derive(Debug)]
#[must_use]
pub struct LoweredPerformance {
    /// The events, ascending in time. Empty when the lowering was refused.
    pub events: Vec<OfflineEvent>,
    /// How many frames the arrangement occupies, including the last note's release.
    pub frames: FrameCount,
    /// What the lowering has to say.
    pub diagnostics: Vec<LoweringDiagnostic>,
}

impl LoweredPerformance {
    /// Whether a parity comparison may read this.
    pub fn fidelity(&self) -> Fidelity {
        Fidelity::of(&self.diagnostics)
    }

    /// Whether the lowering stopped.
    ///
    /// Derived from the diagnostics rather than stored beside them, so the two cannot
    /// disagree. It matters because a refusal and a genuinely note-free arrangement both
    /// produce an empty event list, and only one of them may go on to render: an earlier
    /// revision read the empty list alone and rendered a refused arrangement's tail.
    #[must_use]
    pub fn refused(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity() == Severity::Refused)
    }
}

/// One voice V1 sounds for a note occurrence, in absolute song ticks, with the magnitudes its
/// note-on carries.
#[derive(Debug, Clone, Copy)]
struct Span {
    /// The tick V1 emits the occurrence's note-on at.
    start: u64,
    /// The tick V1's allocator lets go of the voice: the first release of its key at or after
    /// the onset, which is not necessarily the occurrence's own (`v1_voices`).
    end: u64,
    /// The track whose placement places it, whose control V1 applies to its voice.
    track: TrackId,
    pattern: PatternId,
    note: synth_sequencer::NoteId,
    /// The saved pitch, transposed by its placement, as a V2 key.
    key: KeyIdentity,
    /// The saved velocity, revalidated at this boundary.
    velocity: NoteVelocity,
}

/// One onset V1's placement walk plays, before its sequencer ties it to a held note.
#[derive(Debug, Clone, Copy)]
struct Onset {
    /// The absolute tick `pattern_tick_at` resolves to the note's start, in one pass.
    tick: u64,
    /// Where the note's own duration ends, clipped to the song's end, where V1's transport
    /// stops and releases whatever it holds.
    end: u64,
    track: TrackId,
    pattern: PatternId,
    note: synth_sequencer::NoteId,
    key: KeyIdentity,
    velocity: NoteVelocity,
}

/// The most note onsets one instrument's arrangement is expanded to.
///
/// A length override is persisted and a `Repeat` placement plays its pattern for every pass
/// the override spans, so a one-tick pattern placed for `u32::MAX` ticks is four billion
/// onsets. V1 meets each in real time; a lowering expands them up front, so the count is taken
/// from the placements' own arithmetic **before** an onset is pushed, and an arrangement past
/// it is refused by name. `2^18` is ten minutes of thirty-second notes at three hundred beats
/// per minute on eight voices at once, with a margin.
const MAX_NOTE_ONSETS: u64 = 1 << 18;

/// Every voice this instrument's tracks sound, in absolute song ticks, refusing more held at
/// once than the instrument's voices.
///
/// Shared by the event lowering and the event-peak calculation, so the two cannot disagree
/// about which notes the plan contains — the peak is what admission is told, and telling it
/// about a different set than the renderer receives is how a plan is admitted for a load it
/// does not carry.
///
/// Two overlapping notes of **different** keys lower since `P08-S003`: each note-on takes
/// its own identity index and with it its own instance of the instrument's island
/// (`P06-S001`, `P08-S002`), and the plan declares the project's peak concurrency, so the
/// second note is a second voice as it is in V1 — which is what `CORPUS-0005`'s dyad through
/// a shared insert chain measures. Two of **one** key lower since Phase 9, under V1's own
/// release law, which `v1_voices` states. One limit stays refused by name: more voices held
/// at once than the instrument's **voices**, where V1 steals a sounding voice, which this
/// lowerer does not declare, while V2 would instantiate every note. The limit is V1's default
/// voice count, because `instrument_state_dispositions` refuses any other; a tie — a voice
/// ending at the tick another begins — is counted as held, as the plan's declared peak counts
/// it. An independent read of the first form found the voice limit missing.
///
/// Returns `None` when a refusal was recorded.
fn note_spans(
    instrument: InstrumentId,
    song: &Song,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<Vec<Span>> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let spans = note_spans_unchecked(instrument, song, diagnostics)?;
    let voices = crate::project::default_instrument_state()
        .max_voices
        .as_usize();
    // In onset order, so one sweep sees every overlap: a heap of open ends, each voice
    // popping the ends before its onset and pushing its own.
    let mut open: BinaryHeap<Reverse<u64>> = BinaryHeap::new();
    for later in &spans {
        while open.peek().is_some_and(|Reverse(end)| *end < later.start) {
            open.pop();
        }
        open.push(Reverse(later.end));
        if open.len() > voices {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Note {
                    pattern: later.pattern,
                    note: later.note,
                },
                LoweringReason::OwnedByLaterPhase {
                    capability: "more notes held at once than the instrument's voices, where \
                                 V1 steals a sounding voice and V2 would play every note",
                    owner: "the slice that lowers V1's stealing strategy onto ADR-0058's policy",
                },
            ));
            return None;
        }
    }
    Some(spans)
}

/// [`note_spans`] before the voice limit: what the instrument's playing tracks are read from
/// (`P08-S002`), so a project refused for a shared instrument's differing track controls is
/// named for that rather than for the overlap the sharing usually brings.
fn note_spans_unchecked(
    instrument: InstrumentId,
    song: &Song,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<Vec<Span>> {
    let (onsets, song_end) = note_onsets(instrument, song, diagnostics)?;
    Some(v1_voices(&onsets, song_end))
}

/// V1's sequencer and allocator over one instrument's onsets: which onsets sound as voices,
/// and where each voice is let go.
///
/// Two laws, each read at V1's own site rather than assumed:
///
/// - **The tie** (`SequencerEngine::collect_events_at_tick`). An onset at tick `T` whose key
///   a held note of the instrument carries, **ending at `T`**, extends that note to its own
///   end and emits nothing: one voice sustains across a pass boundary or two adjacent
///   placements instead of releasing and retriggering. A tick's onsets are collected before
///   its releases (`check_note_offs`), and in V1's order — placement by placement through the
///   arrangement, each in its pattern's storage order — so a zero-length note joins a same-key
///   note collected after it and is ended by one collected before it. Which of two equal held
///   notes an onset extends cannot matter: both are let go at `T` by the release below.
/// - **The release** (`VoiceAllocator::note_off`). V1's polyphonic release names a pitch and
///   lets go of **every** held voice on it. A voice is therefore let go at the first release
///   of its key at or after its onset — one in the onset's own tick included, since a tick's
///   releases follow its onsets — which is its own only when no other same-key note ends
///   first. A later overlapping note of one key is ended by the earlier one's release, in V1
///   as here, and passes and placements end one another's voices exactly where V1's do and
///   nowhere else. That is V1's behaviour, not an own-occurrence rule; a lowering that gave
///   each note its own release would sound notes V1 cuts.
///
/// The release law is also what makes the compiled stream's pairing exact. A V2 release names
/// the newest open note on the slot with its key, and every release of a key here lets go of
/// every voice of that key open at it, so the releases at one tick close the whole open set
/// whichever way they pair. The events are emitted in V1's order for the same reason: an
/// onset presented before an earlier tick's release of its key at one sample would be paired
/// with that release.
///
/// Every release lands at or before the song's end, where V1's transport stops and lets go of
/// what remains, so a voice with no later release of its key is let go there. `onsets` must
/// be in V1's order, which [`note_onsets`] returns them in. `O(n log n)` in the onsets.
fn v1_voices(onsets: &[Onset], song_end: u64) -> Vec<Span> {
    use std::collections::BTreeMap;
    // The sequencer's held notes by where they end, and each key's release ticks, ascending.
    let mut held: BTreeMap<(u64, KeyIdentity), usize> = BTreeMap::new();
    let mut releases: BTreeMap<KeyIdentity, Vec<u64>> = BTreeMap::new();
    let release_before = |held: &mut BTreeMap<(u64, KeyIdentity), usize>,
                          releases: &mut BTreeMap<KeyIdentity, Vec<u64>>,
                          before: u64| {
        while let Some(entry) = held.first_entry() {
            let (end, key) = *entry.key();
            if end >= before {
                break;
            }
            entry.remove();
            releases.entry(key).or_default().push(end);
        }
    };
    let mut sounding: Vec<&Onset> = Vec::new();
    let mut index = 0;
    while let Some(tick) = onsets.get(index).map(|onset| onset.tick) {
        release_before(&mut held, &mut releases, tick);
        while let Some(onset) = onsets.get(index).filter(|onset| onset.tick == tick) {
            index += 1;
            let tied = (tick, onset.key);
            match held.get_mut(&tied) {
                Some(count) if *count > 1 => *count -= 1,
                Some(_) => {
                    held.remove(&tied);
                }
                None => sounding.push(onset),
            }
            *held.entry((onset.end, onset.key)).or_insert(0) += 1;
        }
        release_before(&mut held, &mut releases, tick.saturating_add(1));
    }
    // What is still held ends where its own duration does, in ascending order.
    for ((end, key), _) in held {
        releases.entry(key).or_default().push(end);
    }

    sounding
        .into_iter()
        .map(|onset| {
            let end = releases
                .get(&onset.key)
                .and_then(|ticks| ticks.get(ticks.partition_point(|tick| *tick < onset.tick)))
                .copied()
                .unwrap_or(song_end);
            Span {
                start: onset.tick,
                end,
                track: onset.track,
                pattern: onset.pattern,
                note: onset.note,
                key: onset.key,
                velocity: onset.velocity,
            }
        })
        .collect()
}

/// Every onset V1's placement walk plays on this instrument, in V1's order, with the song's
/// end it clips the notes' own ends to.
///
/// A placement is active over `[start, start + effective length)`, and `pattern_tick_at` maps
/// each of its ticks into the pattern: a `Repeat` placement wraps at the pattern's length, so
/// a note at pattern tick `s` starts in every pass `k` with `k × length + s` inside the
/// placement; a `Clip` placement plays its pattern once and is silent past it. Either way a
/// note at or past `min(length, effective length)` never starts in pass zero, and a shorter
/// override clips exactly the onsets past it. A note that started keeps ringing past its
/// pass and its placement — V1 releases notes at their own end, not at a boundary.
///
/// V1's order is the order it collects onsets in: by tick, then placement by placement through
/// the arrangement, then the pattern's storage order. Onsets are pushed placement by
/// placement in storage order and sorted stably by tick, which is that order, since one
/// placement contributes one pass to a tick.
fn note_onsets(
    instrument: InstrumentId,
    song: &Song,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<(Vec<Onset>, u64)> {
    // V1's rule: when any track is soloed, only soloed tracks sound.
    let any_soloed = song.tracks().any(|track| track.solo);

    // The song's end as V1 computes it — the later of the last placement's end and the last
    // section's — is where V1's sequencer auto-stops and releases every note it holds. A note
    // whose own duration runs past it is therefore released **there** in V1, so its release is
    // clipped to it here rather than sounded to its authored end. A squash review found the
    // authored end used.
    let song_end = song_end(song, diagnostics)?;

    let mut onsets = Vec::new();
    // The onsets counted so far, against [`MAX_NOTE_ONSETS`], before any is pushed.
    let mut expanded = 0_u64;
    // A track's fader and pan are read once per track rather than once per placement: V1
    // applies them to whatever that track plays, so they are a property of the track.
    let mut reported_tracks: Vec<TrackId> = Vec::new();
    for placement in song.arrangement() {
        let Some(track) = song.track(placement.track_id) else {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Track {
                    track: placement.track_id,
                    name: String::new(),
                },
                LoweringReason::UnresolvedEndpoint {
                    spelling: format!("{:?}", placement.track_id),
                },
            ));
            return None;
        };

        // A placement on another instrument's track is not this plan's to render. Skipping it
        // is the whole reason the track is resolved at all: an earlier revision added every
        // placement in the song to this instrument, which both sounded the wrong notes and
        // raised an overlap refusal against notes that never collide.
        if track.instrument != instrument {
            continue;
        }
        if track.mute || (any_soloed && !track.solo) {
            continue;
        }

        let subject = || ProjectSubject::Track {
            track: placement.track_id,
            name: track.name.clone(),
        };

        // Every saved track field, dispositioned once per track rather than once per placement.
        if !reported_tracks.contains(&placement.track_id) {
            reported_tracks.push(placement.track_id);
            if !track_dispositions(track, diagnostics) {
                return None;
            }
        }

        let Some(pattern) = song.pattern(placement.pattern_id) else {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Pattern {
                    pattern: placement.pattern_id,
                    name: String::new(),
                },
                LoweringReason::UnresolvedEndpoint {
                    spelling: format!("{:?}", placement.pattern_id),
                },
            ));
            return None;
        };

        // A placement that is never active is skipped whatever it holds, because
        // `PatternPlacement::pattern_tick_at` resolves no tick inside it and V1 neither expands
        // nor automates it. Two ways to be never active, and V1 has both: a zero-length
        // **pattern** yields no pattern tick however long its placement is, and a
        // `length_override` of zero ends the placement where it starts. The second was refused
        // below as an override until the squash review read `pattern_tick_at`.
        let length = pattern.length.0;
        let effective = placement.effective_length(pattern.length).0;
        if length == 0 || effective == 0 {
            continue;
        }
        // The pattern ticks a note may start at in this placement: past the pattern's length
        // the pattern ends first, and past the override's the placement does. A note at or
        // past it never starts in pass zero, nor — being later still — in any other.
        let window = length.min(effective);

        // **Validated before it is used in arithmetic.** `Semitones` is a transparent `f32`
        // with a derived `Deserialize`, so a persisted `1e40` arrives as `f32::INFINITY`;
        // `Pitch::transpose` rounds that, saturates the cast to `i16::MAX`, and adds it to a
        // pitch — which overflows and panics in a checked build. An independent review found
        // it. The bound is the keyboard's own width: nothing outside it can move a pitch to
        // another pitch, so a value beyond it is refused rather than saturated into one.
        let transpose = placement.transpose;
        if !transpose.as_f32().is_finite() || transpose.as_f32().abs() > 127.0 {
            diagnostics.push(LoweringDiagnostic::refused(
                subject(),
                LoweringReason::UnsupportedParameterValue {
                    value: format!(
                        "a placement transpose of {} semitones is not a keyboard offset",
                        transpose.as_f32()
                    ),
                },
            ));
            return None;
        }
        // A placement's `gain` is persisted and settable, and **read by nothing that
        // renders**: neither the sequencer's event collection nor either engine's mixing
        // stage consults it, which `placement_gain_is_inert_in_v1` in
        // `offline_instrument_settings` measures as two identical renders. Inert in V1, so
        // it lowers to nothing and is not a mark; an earlier revision reported it as a stage
        // V2 lacked, which V1 lacks too. The test fails the day someone implements it.
        let _ = placement.gain;
        // A length override changes the **note set**, not the level: shorter than its pattern
        // clips the onsets past it, and longer under `Repeat` emits further passes. Both are
        // lowered from `pattern_tick_at`'s own arithmetic below — the window above and the
        // pass count per note — rather than by lowering the source notes once, which would
        // sound a stream V1 never plays. The loop mode is read only there.

        // What V1 runs a playing pattern's notes through before it plays them, checked **here**
        // — on a placement that passed the instrument, mute and solo filters — because this is
        // where V1 runs it: `SequencerEngine::collect_events_at_tick` expands a pattern only
        // under `if audible`, and only for a placement it is walking. A rack on a pattern the
        // arrangement never places, or placed only on a muted track, expands nothing V1 plays;
        // an earlier revision refused every pattern in the song for it, and an independent
        // review found the false refusal. A pooled Note Grid graph that no playing pattern
        // binds is inert for the same reason, so the pool itself is not inspected.
        //
        // Precedence is V1's own: a bound graph that resolves in the pool takes precedence
        // over the rack, and a **dangling** binding falls back to the rack — so the graph is
        // resolved through the pool exactly as `pattern.note_graph().and_then(song.note_graph)`
        // does there, rather than read as a bare `Option`. A graph with **no nodes** has
        // nothing to act with — its expansion is the seeded source, untouched — so it is the
        // pass-through V1 makes of it. That is a structural fact rather than derived state:
        // the spine and processing order are recomputed after load and a freshly deserialized
        // graph does not carry them, so reading them here would call a real graph empty.
        //
        // **Where this stops.** A stage is refused when V1 installs it on a placement it walks
        // and it has something to act with: a rack with a processor, a graph with a node. What
        // the stage then computes — a processor over a pattern with no note, a node off the
        // spine — is not evaluated, exactly as a master effect at neutral settings is refused
        // rather than measured. The contract states that rule; it is not a gap to close.
        let pattern_subject = || ProjectSubject::Pattern {
            pattern: pattern.id,
            name: pattern.name.clone(),
        };
        match pattern
            .note_graph()
            .and_then(|graph| song.note_graph(graph))
        {
            Some(graph) if graph.node_count() > 0 => {
                diagnostics.push(LoweringDiagnostic::refused(
                    pattern_subject(),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a pattern bound to a Note Grid graph, which transforms \
                                     the notes it plays",
                        owner: "Phase 10A, canonical note processing (P07-R001)",
                    },
                ));
                return None;
            }
            // A resolved graph is what V1 runs, whether or not it has nodes — the rack is the
            // `None` arm of its `match` and never runs beside a bound graph. So a node-less
            // graph is pass-through **and** shadows the rack; an independent review found the
            // rack refused underneath it.
            Some(_) => {}
            // A note-processor rack expands a pattern's notes exactly as a per-note ornament
            // does — strums, held pitches, ornaments — so a lowering that emitted the authored
            // notes would sound a stream V1 never plays. The per-note refusal below does not
            // reach it, because the rack lives on the pattern rather than on any note it
            // expands. Found by the persisted-field pin, which is the mechanism working rather
            // than a lucky read.
            None => {
                if !pattern.processors().is_empty() {
                    diagnostics.push(LoweringDiagnostic::refused(
                        pattern_subject(),
                        LoweringReason::OwnedByLaterPhase {
                            capability: "a pattern note-processor rack, which V1 expands into \
                                         the notes it plays",
                            owner: "Phase 10A, canonical note processing (P07-R001)",
                        },
                    ));
                    return None;
                }
            }
        }

        // How many of this placement's notes start at each pattern tick, against the
        // expansion buffer V1 collects one placement's tick into.
        let mut starting: std::collections::BTreeMap<u32, usize> =
            std::collections::BTreeMap::new();
        for note in pattern.notes() {
            let note_subject = ProjectSubject::Note {
                pattern: pattern.id,
                note: note.id,
            };

            // A note-scope graph articulates this one note through a pooled Note Grid graph
            // before the pattern's own stage sees it. Resolved through the pool as V1's
            // `seed_source_at_tick` resolves it: a dangling id is pass-through there, and so is
            // a graph with no nodes. Checked **before** the hidden-note skip below, because V1
            // seeds every note's graph on every active tick regardless of the note's own
            // start: a source-independent generator bound to a note past the pattern's end
            // still emits, so skipping that note first would drop what V1 plays. An independent
            // review found the check on the wrong side of the skip.
            if note
                .note_graph
                .and_then(|graph| song.note_graph(graph))
                .is_some_and(|graph| graph.node_count() > 0)
            {
                diagnostics.push(LoweringDiagnostic::refused(
                    note_subject,
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a note bound to a note-scope Note Grid graph, which \
                                     articulates it before the pattern plays",
                        owner: "Phase 10A, canonical note processing (P07-R001)",
                    },
                ));
                return None;
            }

            // An ornament is the second thing V1 evaluates on every active tick regardless of
            // the note's own start: a lead-in figure's grace hits land *before* `note.start`,
            // so a note at the pattern's end with a lead-in ornament sounds inside the pattern
            // although its own onset never does. Refused before the hidden-note skip for the
            // same reason as the note-scope graph; an independent review found it after.
            if note.ornament.is_some() {
                diagnostics.push(LoweringDiagnostic::refused(
                    note_subject,
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a note ornament, which V1 expands before playing and \
                                     whose lead-in hits land before the note's own onset",
                        owner: "Phase 6, with the expression model",
                    },
                ));
                return None;
            }

            // A note at or past the window is hidden: the sequencer never plays it, because
            // the pattern or the placement ends first. Emitting it would sound a note V1 does
            // not, lengthen the render, and can raise a false voice-limit refusal.
            if note.start.0 >= window {
                continue;
            }
            // V1 collects a placement's onsets at one tick into a buffer of fixed capacity and
            // drops what does not fit, counting it — a note-set change, so refused by name
            // rather than reproduced by dropping the same notes here.
            let at_tick = starting.entry(note.start.0).or_insert(0);
            *at_tick += 1;
            if *at_tick > synth_sequencer::MAX_EXPANSION_EVENTS_PER_TICK {
                diagnostics.push(LoweringDiagnostic::refused(
                    note_subject,
                    LoweringReason::OwnedByLaterPhase {
                        capability: "more notes starting at one tick of one placement than \
                                     V1's expansion buffer holds, where V1 drops the excess",
                        owner: "Phase 10A, canonical note processing (P07-R001)",
                    },
                ));
                return None;
            }
            // The saved pitch, moved by its placement's transpose. **Applied**, not
            // reported: the payload carries a key now, so a placement transposed by a fifth
            // whose notes lowered untransposed would render the wrong music silently.
            //
            // A result off the keyboard falls back to the **authored** pitch, because that is
            // what V1 does — `sequencer_engine::make_pending_note` writes
            // `.transpose(transpose).unwrap_or(expanded.pitch)`. An earlier revision refused
            // the whole performance here, on the belief that V1 dropped such a note; an
            // independent review read the V1 site and showed it does not. Refusing would also
            // have suppressed every unrelated note in the arrangement.
            let transposed = note.pitch.transpose(transpose).unwrap_or(note.pitch);
            let key = match KeyIdentity::new(transposed.as_midi()) {
                Ok(key) => key,
                Err(error) => {
                    diagnostics.push(LoweringDiagnostic::refused(
                        note_subject,
                        LoweringReason::UnsupportedParameterValue {
                            value: error.to_string(),
                        },
                    ));
                    return None;
                }
            };
            // **What this can and cannot catch, stated rather than assumed.** A persisted
            // velocity outside `[0, 1]` never reaches here as itself: `synth_core::Velocity`
            // deserializes through `From<f32>`, whose constructor clamps, so a saved `2.0`
            // arrives as `1.0` and the substitution happens in the project format's own type
            // before this module sees it. An independent review found this comment claiming
            // otherwise. What **does** survive that clamp is `NaN` — `f32::clamp` returns it
            // unchanged — and that is what this refuses, where a diagnostic is still possible
            // and before it multiplies every sample an envelope emits.
            let velocity = match NoteVelocity::new(note.velocity.as_f32()) {
                Ok(velocity) => velocity,
                Err(error) => {
                    diagnostics.push(LoweringDiagnostic::refused(
                        note_subject,
                        LoweringReason::UnsupportedParameterValue {
                            value: error.to_string(),
                        },
                    ));
                    return None;
                }
            };
            // Legato changes **which voices sound**, not how one sounds, so it is refused
            // rather than reported. V1's sequencer ties a legato onset to a held note of the
            // instrument ending at its tick whatever that note's key, retargets it and emits
            // no release for the key it leaves (`collect_events_at_tick`); and V1's allocator
            // routes every legato note-on through its mono path, gliding the first sounding
            // voice — released or not — onto the new key instead of starting a voice of its
            // own (`VoiceAllocator::note_on_expr`). Neither is modelled by `v1_voices`, and
            // the second depends on release tails this lowerer does not compute. Read only on
            // a note that plays, as V1 reads it. Glide alone moves a voice's pitch and starts
            // no other, so it stays a mark below.
            if note.legato {
                diagnostics.push(LoweringDiagnostic::refused(
                    note_subject,
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a legato note, which V1 joins onto a held voice of any key \
                                     and glides a sounding voice onto instead of starting one",
                        owner: "Phase 6, with the expression model",
                    },
                ));
                return None;
            }
            if note.glide.is_some() {
                diagnostics.push(LoweringDiagnostic::unrepresented(
                    note_subject.clone(),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "per-note glide",
                        owner: "Phase 6, with the expression model",
                    },
                ));
            }
            // An expression is not decoration: V1 shapes the note with it before playing, and
            // it can suppress the note outright. Emitting the authored span as if it were
            // absent would sound notes V1 does not, and silence none it does. Unlike the
            // ornament above it acts only when the note itself plays, so a hidden note's
            // expression is never read.
            if note.expression.is_some() {
                diagnostics.push(LoweringDiagnostic::refused(
                    note_subject.clone(),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a note expression, which V1 applies before playing and \
                                     which can suppress the note entirely",
                        owner: "Phase 6, with the expression model",
                    },
                ));
                return None;
            }

            let Some(duration) = note.duration else {
                // A note with no duration never ends, so it has no release to place. V1
                // sustains it to the pattern's end; deciding that here would be inventing a
                // length the project does not state.
                diagnostics.push(LoweringDiagnostic::refused(
                    note_subject,
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a note with no declared duration",
                        owner: "Phase 6",
                    },
                ));
                return None;
            };

            // The passes `pattern_tick_at` starts this note in: one under `Clip`, and under
            // `Repeat` every `k` with `k × length + start < effective`, which is at least one
            // because `start < window ≤ effective`. Counted before any is pushed, so a
            // runaway override is refused by its arithmetic rather than by being walked.
            let first = u64::from(note.start.0);
            let period = u64::from(length);
            let passes = match placement.loop_mode {
                PlacementLoopMode::Clip => 1,
                PlacementLoopMode::Repeat => {
                    u64::from(effective).saturating_sub(first).saturating_sub(1) / period + 1
                }
            };
            expanded = expanded.saturating_add(passes);
            if expanded > MAX_NOTE_ONSETS {
                diagnostics.push(LoweringDiagnostic::refused(
                    pattern_subject(),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "an arrangement whose placements expand to more note \
                                     occurrences than the bounded smoke scope lowers",
                        owner: "ADR-0028, with the long-running job contract",
                    },
                ));
                return None;
            }

            for pass in 0..passes {
                // Checked, because a placement start is persisted and a `u64` sum can wrap. A
                // wrapped release lands before its own onset, which is a note that never ends.
                let Some(tick) = pass
                    .checked_mul(period)
                    .and_then(|offset| offset.checked_add(first))
                    .and_then(|offset| placement.start.0.checked_add(offset))
                else {
                    diagnostics.push(LoweringDiagnostic::refused(
                        note_subject,
                        LoweringReason::UnsupportedParameterValue {
                            value: "the note's absolute position does not fit".to_owned(),
                        },
                    ));
                    return None;
                };
                let Some(end) = tick.checked_add(u64::from(duration.0)) else {
                    diagnostics.push(LoweringDiagnostic::refused(
                        note_subject,
                        LoweringReason::UnsupportedParameterValue {
                            value: "the note's release does not fit".to_owned(),
                        },
                    ));
                    return None;
                };
                // Released no later than V1 releases it. The onset is inside the song by
                // construction — a placement ends no later than the song does — so the clip
                // cannot invert a span.
                onsets.push(Onset {
                    tick,
                    end: end.min(song_end),
                    track: placement.track_id,
                    pattern: pattern.id,
                    note: note.id,
                    key,
                    velocity,
                });
            }
        }
    }

    // Stable, so one tick keeps the placement and storage order the onsets were pushed in.
    onsets.sort_by_key(|onset| onset.tick);
    Some((onsets, song_end))
}

/// The first track that would sound a note through `instrument`, for an instrument the
/// project does not hold.
///
/// V1 plays such a track: `route_sequencer_events` resolves an instrument it cannot find to
/// the engine's **first** instrument rather than dropping the note. A lowering skips every
/// track whose instrument it does not lower, so without this the track's notes would vanish
/// from an admitted plan. The caller refuses the reference by name instead of rebinding it to
/// a position. Only a track that would sound is reported: a muted or soloed-out track, an
/// inactive placement, a hidden note and a pattern holding no note all play nothing in V1,
/// and refusing them would refuse a project V1 renders exactly as this one.
///
/// Asked of [`note_onsets`] itself, so it agrees with what a lowering of the instrument would
/// emit. Where that walk refuses — a note construct it does not carry, on a track that plays
/// it — the first audible, active placement on such a track is reported, since V1 plays
/// that placement through the fallback too.
pub(super) fn first_track_sounding(instrument: InstrumentId, song: &Song) -> Option<TrackId> {
    let mut ignored = Vec::new();
    if let Some((onsets, _)) = note_onsets(instrument, song, &mut ignored) {
        return onsets.first().map(|onset| onset.track);
    }
    let any_soloed = song.tracks().any(|track| track.solo);
    song.arrangement()
        .iter()
        .find(|placement| {
            song.track(placement.track_id).is_some_and(|track| {
                track.instrument == instrument && !track.mute && (!any_soloed || track.solo)
            }) && song.pattern(placement.pattern_id).is_some_and(|pattern| {
                pattern.length.0 > 0 && placement.effective_length(pattern.length).0 > 0
            })
        })
        .map(|placement| placement.track_id)
}

/// The tracks that play one instrument and the balance stage they share (`P08-S002`).
///
/// V1 applies a track's volume, pan and audibility to every voice the track plays, so a
/// track that places no audible note has no voice for its control to reach and is inert;
/// the tracks that matter are exactly those [`note_spans`] takes a span from. One such track
/// owns the instrument's stage. Two or more with **equal** static controls are one stage
/// too — every voice gets the same gains — but a track lane on any of them would then be a
/// per-voice difference this plan cannot carry, which [`active_lanes`] refuses. Two with
/// differing controls are V1's per-voice gain and are refused here by name, until ADR-0034
/// decides what a track, a source and a channel are to each other.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub(super) struct PlayingTracks {
    /// Every track a span comes from, in first-span order.
    pub tracks: Vec<TrackId>,
    /// The stage they all lower to.
    pub stage: super::graph::TrackStage,
}

/// The playing tracks of `instrument`, `None` where it plays nothing, or `Err` after a
/// refusal was recorded.
///
/// The spans are walked with their own diagnostics discarded: a refusal in that walk is
/// the performance lowering's to name, once, and an instrument whose walk refuses plays
/// nothing here.
pub(super) fn playing_tracks(
    instrument: InstrumentId,
    song: &Song,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Result<Option<PlayingTracks>, ()> {
    let mut ignored = Vec::new();
    let Some(spans) = note_spans_unchecked(instrument, song, &mut ignored) else {
        return Ok(None);
    };
    let mut tracks: Vec<TrackId> = Vec::new();
    for span in &spans {
        if !tracks.contains(&span.track) {
            tracks.push(span.track);
        }
    }
    let Some(first) = tracks.first().and_then(|id| song.track(*id)) else {
        return Ok(None);
    };
    for other in tracks.iter().skip(1).filter_map(|id| song.track(*id)) {
        if other.volume != first.volume || other.pan != first.pan {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Track {
                    track: other.id,
                    name: other.name.clone(),
                },
                LoweringReason::OwnedByLaterPhase {
                    capability: "an instrument shared by two tracks with differing track \
                                 controls, which V1 applies per voice",
                    owner: "ADR-0034, with the track, source and channel ownership model",
                },
            ));
            return Err(());
        }
    }
    let subject = || ProjectSubject::Track {
        track: first.id,
        name: first.name.clone(),
    };
    // V1's own reads: the volume is a `NormalizedValue`, so within `0..1` by its type, and
    // the pan a `BipolarValue`; only a value that is not a number can fail either, and it is
    // refused by name rather than substituted.
    let level = match synth_engine_v2::quantities::Amplitude::new(first.volume.as_f32()) {
        Ok(level) => level,
        Err(error) => {
            diagnostics.push(LoweringDiagnostic::refused(
                subject(),
                LoweringReason::UnsupportedParameterValue {
                    value: error.to_string(),
                },
            ));
            return Err(());
        }
    };
    let pan = match synth_engine_v2::controller::BipolarLevel::new(first.pan.as_f32()) {
        Ok(pan) => pan,
        Err(error) => {
            diagnostics.push(LoweringDiagnostic::refused(
                subject(),
                LoweringReason::UnsupportedParameterValue {
                    value: error.to_string(),
                },
            ));
            return Err(());
        }
    };
    Ok(Some(PlayingTracks {
        tracks,
        stage: super::graph::TrackStage {
            level,
            pan,
            // A track a span comes from passed V1's mute and solo filters, so it is audible.
            muted: false,
        },
    }))
}

/// The most notes the arrangement holds open at once across every instrument, floored at
/// one (`P08-S002`).
///
/// What the plan's one compiled producer declares, and so how many times the voice scope
/// is instantiated. Counted over the **sample positions** the events are emitted at, through
/// the same tempo map, not over ticks: two ticks can round to one sample at a low rate and a
/// high tempo, and what the minter sees is the sample. A note ending at the sample another
/// begins at is counted as **overlapping**: the events at one sample keep the order they
/// were emitted in — one instrument's edges before the next's — so a note-on can be
/// presented before the release that would have freed an index, and the declaration is a
/// bound admission holds the stream to; one voice too generous costs an idle instance where
/// one too tight refuses the stream. An earlier revision ordered every release before every
/// note-on at one sample instead, which put a note whose two edges round to one sample after
/// its own release and aborted the render; the revision after it counted in ticks, which
/// missed two ticks rounding to one sample across two instruments — an independent read
/// found each. Per-instrument stealing is still refused by [`note_spans`]. A tempo map that
/// cannot be built, or a position that does not fit, leaves the floor; the performance
/// lowering refuses both by name.
pub(super) fn peak_concurrency(
    instruments: &[InstrumentId],
    song: &Song,
    sample_rate: SampleRate,
) -> HeldNoteCount {
    let mut ignored = Vec::new();
    let Ok(tempo) = lower_tempo(song, sample_rate, &mut ignored) else {
        return HeldNoteCount::measured(1);
    };
    let mut edges: Vec<(u64, bool)> = Vec::new();
    for instrument in instruments {
        for span in note_spans(*instrument, song, &mut ignored).unwrap_or_default() {
            for (tick, on) in [(span.start, true), (span.end, false)] {
                let Ok(position) = tempo.position_of(MusicalTick::new(tick)) else {
                    return HeldNoteCount::measured(1);
                };
                edges.push((position.as_u64(), on));
            }
        }
    }
    // Onsets before releases at one sample, so a note ending where another begins counts.
    edges.sort_by_key(|(frame, on)| (*frame, !*on));
    let (mut open, mut peak) = (0_u32, 1_u32);
    for (_, on) in edges {
        if on {
            open = open.saturating_add(1);
            peak = peak.max(open);
        } else {
            open = open.saturating_sub(1);
        }
    }
    HeldNoteCount::measured(peak)
}

/// What one lane writes, once its target is resolved (`P08-S002`).
///
/// V1's targets, each keyed as V1 keys its dedup and its override maps: an instrument's
/// parameter, a track's control, or the master volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LaneTarget {
    /// An instrument's channel state or one of its module parameters.
    Instrument(InstrumentId, AutoInstrumentParam),
    /// A track's fader, pan or mute, applied to the voices the track plays.
    Track(TrackId, TrackParam),
    /// The project's master volume.
    Master,
}

impl LaneTarget {
    /// V1's label for the target, for a diagnostic.
    fn display_name(self) -> String {
        match self {
            Self::Instrument(instrument, param) => {
                format!("Inst {} {}", instrument.as_u64(), param.display_name())
            }
            Self::Track(track, param) => format!("Track {} {}", track.0, param.display_name()),
            Self::Master => "Master Volume".to_owned(),
        }
    }
}

/// Which instrument a playing track's stage belongs to (`P08-S002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TrackOwner {
    /// The one track that plays the instrument, whose lanes write its balance stage.
    Owned(InstrumentId),
    /// One of several tracks playing the instrument with equal controls: a lane on it would
    /// be a per-voice difference, refused until ADR-0034.
    Shared(InstrumentId),
    /// A track that plays the instrument on a plan lowered **without** its balance stage —
    /// the one-instrument form — so a lane on it has nowhere to land and is refused rather
    /// than dropped as inert. An independent read found it dropped.
    Unstaged(InstrumentId),
}

/// Where an instrument lane lands in one plan (`P08-S002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LaneLanding {
    /// On a declared control the plan holds.
    Lowered,
    /// Nowhere in V1 either: no module of the type, so the lane is V1's no-op.
    Inert,
    /// On a stage V1 has and this plan was lowered without — the instrument's channel in
    /// the one-instrument form — so the lane is refused rather than dropped.
    Unstaged,
}

/// What the lanes may address in one plan (`P08-S002`).
pub(super) struct LaneScope<'a> {
    /// Where an instrument's lane on a parameter lands: `None` for an instrument the
    /// project does not hold, whose lane V1's `find` never resolves.
    pub declares: &'a dyn Fn(InstrumentId, AutoInstrumentParam) -> Option<LaneLanding>,
    /// Every track that plays a note, and whose stage it writes. A track absent here plays
    /// nothing, so V1 writes its control slot and no voice reads it: inert.
    pub tracks: Vec<(TrackId, TrackOwner)>,
    /// Whether the plan holds a master trim for a master volume lane to write.
    pub master: bool,
}

/// One lane V1 would run, with the ticks it is active over.
struct ActiveLane<'a> {
    lane: &'a AutomationLane,
    placement: &'a PatternPlacement,
    pattern: &'a Pattern,
    target: LaneTarget,
    /// The first absolute tick V1 reads the lane at.
    start: u64,
    /// One past the last: `pattern_tick_at` resolves no tick from here on.
    end: u64,
}

/// One value V1 emits for one target, placed in the plan but not yet on a slot.
#[derive(Debug, Clone, Copy)]
struct LaneWrite {
    /// The plan position of the tick V1 emits it at.
    position: u64,
    target: LaneTarget,
    /// The lane's own value, before V1 denormalizes it.
    value: NormalizedValue,
    /// The pattern whose lane emitted it, for a diagnostic.
    pattern: PatternId,
}

/// The most ticks one lowering walks for its lanes, summed over every lane.
///
/// V1 evaluates a lane on every tick its placement is active, and this walk is V1's; but V1
/// does it in real time over the song's own length, and a lowering does it up front. The
/// smoke render's own bound is six hundred seconds of audio, which bounds nothing here: a
/// tempo is any finite positive number, so a placement of few frames can hold any number of
/// ticks. The walk is therefore bounded in ticks, and the bound is stated rather than
/// assumed: `2^25` ticks is six hundred seconds at three hundred beats per minute for the six
/// targets together, with a margin — three seconds or so of evaluation at the outside. An
/// arrangement past it is refused by name before a tick is walked. An independent read
/// found the walk unbounded.
const MAX_AUTOMATION_TICKS: u64 = 1 << 25;

/// Every lane V1 runs, over every placement, classified against the plan's scope.
///
/// Walked over **every** placement rather than the audible ones, because V1 runs a pattern's
/// automation whether or not its track's notes are audible — a muted host track still
/// carries its fades — and a lane names its target itself, so a placement anywhere can
/// write anything. What the walk classifies (`P08-S002`):
///
/// - an instrument lane on one of the six module parameters lowers to its module's control,
///   and one on `Volume` or `Pan` to the instrument's channel — V1 sets the instrument's
///   own fader and pan from them, outside its override layer, so neither is restored at the
///   song's end; a lane naming an instrument the project does not hold is V1's failed
///   `find` and lowers to nothing, as does one on a parameter no module of the type declares;
/// - a module-addressed lane names a module positionally and denormalizes through the
///   descriptor `apply_module_param_override` reads; it is refused for a later slice of
///   Phase 7;
/// - a track lane over the fader, pan or mute lowers to the balance stage of the instrument
///   the track alone plays; on a track that plays nothing it is V1's write to a slot no
///   voice reads and lowers to nothing; on a track sharing its instrument it is a per-voice
///   difference refused until ADR-0034; a track pitch lane is a channel-scoped pitch offset
///   the controller layer owns. A lane hosted by its placement resolves to the placement's
///   track, as V1's placement walk resolves it;
/// - a master volume lane lowers to the master trim where the plan holds one.
///
/// A lane with no points is not automation: `value_at` returns `None` for it and V1 emits
/// nothing. A placement that is never active — a zero-length pattern, or a zero-length
/// override — is skipped whatever it holds, because `pattern_tick_at` resolves no tick in it.
/// The inert cases are dropped **before** the conflict check below: two inert lanes conflict
/// over nothing. An independent read found them refused.
///
/// Returns `None` when a refusal was recorded, including two lanes writing one target over
/// one tick.
fn active_lanes<'a>(
    scope: &LaneScope<'_>,
    song: &'a Song,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<Vec<ActiveLane<'a>>> {
    let mut lanes = Vec::new();
    for placement in song.arrangement() {
        // A placement naming no pattern is refused by the note walk when it is this
        // instrument's, and `Song::calculate_length` skips it; there is nothing to read here.
        let Some(pattern) = song.pattern(placement.pattern_id) else {
            continue;
        };
        if pattern.length.0 == 0 || placement.effective_length(pattern.length).0 == 0 {
            continue;
        }
        let subject = || ProjectSubject::Pattern {
            pattern: pattern.id,
            name: pattern.name.clone(),
        };
        // The ticks `pattern_tick_at` resolves: a `Repeat` placement wraps to its end, a
        // `Clip` placement plays the source once and is silent past it.
        let start = placement.start.0;
        let end = placement.end(pattern.length).0;
        let end = match placement.loop_mode {
            PlacementLoopMode::Repeat => end,
            PlacementLoopMode::Clip => end.min(start.saturating_add(u64::from(pattern.length.0))),
        };

        for lane in &pattern.automation {
            if lane.is_empty() {
                continue;
            }
            // V1's own resolution of a host-track lane: the placement's track.
            let Some(resolved) = lane.target.resolved(Some(placement.track_id)) else {
                continue;
            };
            let reason = match &resolved {
                AutomationTarget::Instrument {
                    instrument: target,
                    param,
                } => {
                    let Some(landing) = (scope.declares)(*target, *param) else {
                        continue;
                    };
                    match landing {
                        LaneLanding::Inert => continue,
                        LaneLanding::Unstaged => {
                            diagnostics.push(LoweringDiagnostic::refused(
                                subject(),
                                LoweringReason::OwnedByLaterPhase {
                                    capability: "an instrument volume or pan lane, on a plan \
                                                 lowered without the instrument's channel",
                                    owner: "the whole-project lowering, which places the \
                                            channel",
                                },
                            ));
                            return None;
                        }
                        LaneLanding::Lowered => {}
                    }
                    lanes.push(ActiveLane {
                        lane,
                        placement,
                        pattern,
                        target: LaneTarget::Instrument(*target, *param),
                        start,
                        end,
                    });
                    continue;
                }
                AutomationTarget::Module {
                    instrument: target, ..
                } => {
                    if (scope.declares)(*target, AutoInstrumentParam::Volume).is_none() {
                        continue;
                    }
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a module-addressed automation lane, which V1 resolves \
                                     positionally and denormalizes through the module's own \
                                     descriptor",
                        owner: "Phase 7, in a later slice",
                    }
                }
                AutomationTarget::Track {
                    track: Some(track),
                    param,
                } => {
                    let Some((_, owner)) = scope.tracks.iter().find(|(id, _)| id == track) else {
                        continue;
                    };
                    match (param, owner) {
                        (TrackParam::Pitch, _) => LoweringReason::OwnedByLaterPhase {
                            capability: "a track pitch lane, a channel-scoped pitch offset \
                                         applied to every voice the track plays",
                            owner: "Phase 7, with the controller layer",
                        },
                        (_, TrackOwner::Shared(_)) => LoweringReason::OwnedByLaterPhase {
                            capability: "a track lane on an instrument two tracks share, which \
                                         V1 applies to that track's voices alone",
                            owner: "ADR-0034, with the track, source and channel ownership \
                                    model",
                        },
                        (_, TrackOwner::Unstaged(_)) => LoweringReason::OwnedByLaterPhase {
                            capability: "a track lane over the fader, pan or mute, on a plan \
                                         lowered without the track's balance stage",
                            owner: "the whole-project lowering, which places the stage",
                        },
                        (_, TrackOwner::Owned(_)) => {
                            lanes.push(ActiveLane {
                                lane,
                                placement,
                                pattern,
                                target: LaneTarget::Track(*track, *param),
                                start,
                                end,
                            });
                            continue;
                        }
                    }
                }
                // Unreachable after `resolved` with a host: kept so a shape that escapes it
                // is refused rather than silently dropped.
                AutomationTarget::Track { track: None, .. } => LoweringReason::OwnedByLaterPhase {
                    capability: "a track lane that resolved to no track",
                    owner: "the sequencer's placement walk",
                },
                AutomationTarget::Global(GlobalParam::MasterVolume) => {
                    if scope.master {
                        lanes.push(ActiveLane {
                            lane,
                            placement,
                            pattern,
                            target: LaneTarget::Master,
                            start,
                            end,
                        });
                        continue;
                    }
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a master volume lane, on a plan lowered without a master",
                        owner: "the whole-project lowering, which places the master trim",
                    }
                }
            };
            diagnostics.push(LoweringDiagnostic::refused(subject(), reason));
            return None;
        }
    }

    // Two writers on one target at one sample. Lanes on one target sorted by their first
    // tick: any lane starting before its predecessor ends shares every tick from there on
    // with it, and each such tick has two absolute writers whatever the two values are.
    lanes.sort_by_key(|lane| (lane.start, lane.end));
    for (index, second) in lanes.iter().enumerate() {
        let conflicting = lanes[..index]
            .iter()
            .find(|first| first.target == second.target && second.start < first.end);
        if let Some(first) = conflicting {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Pattern {
                    pattern: second.pattern.id,
                    name: second.pattern.name.clone(),
                },
                LoweringReason::ConflictingWriters {
                    target: second.target.display_name(),
                    first: first.pattern.id,
                    second: second.pattern.id,
                },
            ));
            return None;
        }
    }
    Some(lanes)
}

/// The values V1 emits for these lanes, placed in the plan, in position order.
///
/// V1's own walk: every tick a placement is active, the lane's value at the placement's
/// pattern tick, emitted when it has moved by more than the sequencer's threshold since the
/// last emission **for that target** — across placements, because V1 keys its last value by
/// target rather than by lane, so a second placement's first tick emits only what differs
/// from where the first left off. The lanes on one target are disjoint in ticks here, which
/// [`active_lanes`] established, so walking them in start order is walking the song in tick
/// order for that target.
///
/// Disjoint in ticks is not disjoint in samples: at a low rate and a high tempo two ticks
/// round to one frame, so a lane's last emission and its successor's first can land on one
/// sample. That is two absolute writers at one sample as much as an overlap is, and it is
/// refused here, where the positions are known — the same refusal, naming both patterns. Two
/// emissions of **one** lane on one frame are one writer, and the later one is in force, as
/// it is in V1's block.
///
/// Linear in the ticks the placements span, bounded by [`MAX_AUTOMATION_TICKS`] and refused
/// by name past it, and run off the audio thread.
fn placed_writes(
    lanes: &[ActiveLane<'_>],
    tempo: &TempoMap,
) -> Result<Vec<LaneWrite>, Box<LoweringDiagnostic>> {
    let ticks = lanes
        .iter()
        .fold(0_u64, |sum, lane| sum.saturating_add(lane.end - lane.start));
    if ticks > MAX_AUTOMATION_TICKS {
        return Err(Box::new(LoweringDiagnostic::refused(
            ProjectSubject::Project,
            LoweringReason::OwnedByLaterPhase {
                capability: "an arrangement whose automation spans more ticks than the \
                             bounded smoke scope walks",
                owner: "ADR-0028, with the long-running job contract",
            },
        )));
    }

    let mut writes = Vec::new();
    // Per target: the last emitted value, and the last placed write's position and lane.
    let mut last: Vec<(LaneTarget, f32, u64, usize)> = Vec::new();
    for (writer, lane) in lanes.iter().enumerate() {
        for tick in lane.start..lane.end {
            let Some(pattern_tick) = lane
                .placement
                .pattern_tick_at(Tick(tick), lane.pattern.length)
            else {
                continue;
            };
            let Some(value) = lane.lane.value_at(pattern_tick) else {
                continue;
            };
            let previous = last.iter_mut().find(|(target, ..)| *target == lane.target);
            let changed = previous.as_ref().is_none_or(|(_, emitted, ..)| {
                (value.as_f32() - *emitted).abs() > AUTOMATION_DEDUP_THRESHOLD
            });
            if !changed {
                continue;
            }
            let position = tempo
                .position_of(MusicalTick::new(tick))
                .map_err(|error| {
                    Box::new(LoweringDiagnostic::refused(
                        ProjectSubject::Pattern {
                            pattern: lane.pattern.id,
                            name: lane.pattern.name.clone(),
                        },
                        LoweringReason::UnsupportedParameterValue {
                            value: error.to_string(),
                        },
                    ))
                })?
                .as_u64();
            match previous {
                Some((_, emitted, placed, by)) => {
                    if *placed == position && *by != writer {
                        let first = &lanes[*by];
                        return Err(Box::new(LoweringDiagnostic::refused(
                            ProjectSubject::Pattern {
                                pattern: lane.pattern.id,
                                name: lane.pattern.name.clone(),
                            },
                            LoweringReason::ConflictingWriters {
                                target: lane.target.display_name(),
                                first: first.pattern.id,
                                second: lane.pattern.id,
                            },
                        )));
                    }
                    *emitted = value.as_f32();
                    *placed = position;
                    *by = writer;
                }
                None => last.push((lane.target, value.as_f32(), position, writer)),
            }
            writes.push(LaneWrite {
                position,
                target: lane.target,
                value,
                pattern: lane.pattern.id,
            });
        }
    }
    // Stable, so two targets emitting at one position keep the order V1 walks the lanes in.
    writes.sort_by_key(|write| write.position);
    Ok(writes)
}

/// Whether a lane's write is cleared where V1's transport stops.
///
/// V1 keeps two kinds of automation state: the transient overrides — a module parameter's,
/// and the track control map — which `stop` clears, so the tail after the song hears the
/// authored values; and the instrument's own fader and pan and the master volume, which a
/// lane **sets** and nothing restores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Restore {
    AtSongEnd,
    Never,
}

/// Where V1's automation lands in one lowered instrument (`P07-S002b`, `P08-S002`).
///
/// V1's `apply_normalized_override` finds the **first** module of the parameter's type in the
/// instrument's graph — a `BTreeMap` keyed by `ModuleId`, so the lowest identity of that type
/// — and denormalizes the lane's value through that module's own descriptor. Both are
/// resolved once here, from the identities the graph was lowered through and from V1's own
/// module factory, and read per write. A missing module is V1's no-op: the lane is inert
/// there and lowers to nothing here. The instrument's channel and its balance stage, where
/// the graph lowering inserted them, are where its volume and pan lanes and its playing
/// track's lanes land.
#[derive(Debug)]
#[must_use]
pub struct AutomationTargets {
    filter: Option<(NodeId, ModuleDescriptor)>,
    envelope: Option<(NodeId, ModuleDescriptor)>,
    /// The instrument's mix channel, when one was inserted.
    channel: Option<NodeId>,
    /// The channel's post-fader sends (`P08-S004`), which carry the channel's fader and pan
    /// again and so take every write the channel's take.
    post_fader_sends: Vec<NodeId>,
    /// The instrument's balance stage and the tracks whose control it carries.
    balance: Option<(NodeId, Vec<TrackId>)>,
}

impl AutomationTargets {
    /// Resolve the two module types V1's instrument automation addresses.
    pub fn resolve(identities: &ResolvedIdentities) -> Self {
        let first = |kind: ModuleType| {
            identities
                .pairs()
                .filter(|(id, _)| id.module_type == kind)
                .min_by_key(|(id, _)| *id)
                .and_then(|(_, node)| {
                    crate::module_factory::create_voice_module(kind)
                        .map(|(_, declarations)| (node, declarations))
                })
        };
        Self {
            filter: first(ModuleType::Filter),
            envelope: first(ModuleType::Envelope),
            channel: None,
            post_fader_sends: Vec::new(),
            balance: None,
        }
    }

    /// With the instrument's mix channel, where its volume and pan lanes land.
    pub fn with_channel(mut self, channel: NodeId) -> Self {
        self.channel = Some(channel);
        self
    }

    /// With the channel's post-fader sends, which its volume and pan lanes fan out to
    /// (`P08-S004`): V1 forms each tap's gain from the channel's current fader and pan.
    pub fn with_post_fader_sends(mut self, sends: Vec<NodeId>) -> Self {
        self.post_fader_sends = sends;
        self
    }

    /// With the instrument's balance stage and the tracks it carries the control of.
    pub fn with_balance(mut self, balance: NodeId, tracks: Vec<TrackId>) -> Self {
        self.balance = Some((balance, tracks));
        self
    }

    /// Where V1's write to this parameter lands in the lowered graph.
    fn declares(&self, param: AutoInstrumentParam) -> LaneLanding {
        match param {
            AutoInstrumentParam::Volume | AutoInstrumentParam::Pan => {
                if self.channel.is_some() {
                    LaneLanding::Lowered
                } else {
                    LaneLanding::Unstaged
                }
            }
            _ => {
                let declared = crate::mod_grid_build::instrument_param_module(param).is_some_and(
                    |(kind, _, _)| match kind {
                        ModuleType::Filter => self.filter.is_some(),
                        ModuleType::Envelope => self.envelope.is_some(),
                        _ => false,
                    },
                );
                if declared {
                    LaneLanding::Lowered
                } else {
                    LaneLanding::Inert
                }
            }
        }
    }

    /// Whether V1 would find a module for this parameter, from the saved modules alone.
    ///
    /// The peak is counted before the graph is lowered, so it cannot ask the resolved
    /// targets; it asks the saved patch the same question. A module of the type that later
    /// fails to lower refuses the whole lowering, so the two answers cannot differ for a plan
    /// that renders. The channel is always inserted for a project's instrument, so its two
    /// lanes always land.
    fn declared_in(param: AutoInstrumentParam, modules: &[ModuleState]) -> LaneLanding {
        let declared =
            match param {
                AutoInstrumentParam::Volume | AutoInstrumentParam::Pan => true,
                _ => crate::mod_grid_build::instrument_param_module(param).is_some_and(
                    |(kind, _, _)| modules.iter().any(|module| module.module_type == kind),
                ),
            };
        if declared {
            LaneLanding::Lowered
        } else {
            LaneLanding::Inert
        }
    }

    /// Whether this instrument's balance stage carries the track's control.
    fn carries(&self, track: TrackId) -> bool {
        self.balance
            .as_ref()
            .is_some_and(|(_, tracks)| tracks.contains(&track))
    }

    /// The write V1's emission becomes: the node, the control, the value in its unit, and
    /// whether V1's transport stop restores it.
    ///
    /// `Ok(None)` is V1's no-op — no module of the type — and `Err` names a value the
    /// control's unit refuses, which the descriptor's clamped range makes unreachable and
    /// which is refused by name rather than assumed away.
    fn override_value(
        &self,
        param: AutoInstrumentParam,
        value: NormalizedValue,
    ) -> Result<Vec<(NodeId, ParameterId, ParameterValue, Restore)>, String> {
        // V1's channel state, set directly: `set_volume(Gain::new(value))` and
        // `set_pan(BipolarValue::new(value × 2 − 1))`, and never restored. The channel's
        // post-fader sends read the same state (`P08-S004`), so the write fans out to each.
        match param {
            AutoInstrumentParam::Volume => {
                let Some(channel) = self.channel else {
                    return Ok(Vec::new());
                };
                let level = synth_engine_v2::quantities::Amplitude::new(value.as_f32())
                    .map_err(|error| error.to_string())?;
                let value = ParameterValue::from_amplitude(level);
                let mut writes = vec![(channel, parameters::CHANNEL_FADER, value, Restore::Never)];
                for send in &self.post_fader_sends {
                    writes.push((
                        *send,
                        parameters::POST_FADER_SEND_FADER,
                        value,
                        Restore::Never,
                    ));
                }
                return Ok(writes);
            }
            AutoInstrumentParam::Pan => {
                let Some(channel) = self.channel else {
                    return Ok(Vec::new());
                };
                let pan = synth_engine_v2::controller::BipolarLevel::new(
                    BipolarValue::new(value.as_f32() * 2.0 - 1.0).as_f32(),
                )
                .map_err(|error| error.to_string())?;
                let value = ParameterValue::from_bipolar(pan);
                let mut writes = vec![(channel, parameters::CHANNEL_PAN, value, Restore::Never)];
                for send in &self.post_fader_sends {
                    writes.push((
                        *send,
                        parameters::POST_FADER_SEND_PAN,
                        value,
                        Restore::Never,
                    ));
                }
                return Ok(writes);
            }
            _ => {}
        }
        let Some((kind, _, key)) = crate::mod_grid_build::instrument_param_module(param) else {
            return Ok(Vec::new());
        };
        let resolved = match kind {
            ModuleType::Filter => self.filter.as_ref(),
            ModuleType::Envelope => self.envelope.as_ref(),
            _ => None,
        };
        let Some((node, declarations)) = resolved else {
            return Ok(Vec::new());
        };
        // V1's own range and curve: the descriptor's `denormalize`, which clamps the lane's
        // value into `[0, 1]` and maps it as the widget does — logarithmic for the corner,
        // exponential for a time, linear for the rest.
        let Some(declared) = declarations.find_parameter(key) else {
            return Err(format!(
                "{} is not a parameter V1's {kind:?} declares",
                param.display_name()
            ));
        };
        let denormalized = declared.denormalize(value.as_f32());
        let (parameter, value) = match param {
            AutoInstrumentParam::FilterCutoff => (
                parameters::FILTER_CUTOFF,
                CutoffFrequency::new(denormalized)
                    .map(ParameterValue::from_cutoff)
                    .map_err(|error| error.to_string())?,
            ),
            AutoInstrumentParam::FilterResonance => (
                parameters::FILTER_RESONANCE,
                Resonance::new(super::graph::v1_quality(denormalized))
                    .map(ParameterValue::from_resonance)
                    .map_err(|error| error.to_string())?,
            ),
            AutoInstrumentParam::Attack
            | AutoInstrumentParam::Decay
            | AutoInstrumentParam::Release => (
                match param {
                    AutoInstrumentParam::Attack => parameters::ENVELOPE_ATTACK,
                    AutoInstrumentParam::Decay => parameters::ENVELOPE_DECAY,
                    _ => parameters::ENVELOPE_RELEASE,
                },
                Seconds::new(denormalized)
                    .map(ParameterValue::from_seconds)
                    .map_err(|error| error.to_string())?,
            ),
            AutoInstrumentParam::Sustain => (
                parameters::ENVELOPE_SUSTAIN,
                NormalizedLevel::new(denormalized)
                    .map(ParameterValue::from_level)
                    .map_err(|error| error.to_string())?,
            ),
            AutoInstrumentParam::Volume | AutoInstrumentParam::Pan => return Ok(Vec::new()),
        };
        Ok(vec![(*node, parameter, value, Restore::AtSongEnd)])
    }

    /// The write a track lane's emission becomes on this instrument's balance stage.
    ///
    /// V1's own conversions from `SequencerEngine`'s placement walk: the volume as it is,
    /// the pan through `NormalizedValue::to_bipolar`, the mute as `value ≥ 0.5`; all three
    /// live in the track control map `stop` clears, so all three are restored.
    fn track_value(
        &self,
        param: TrackParam,
        value: NormalizedValue,
    ) -> Result<Option<(NodeId, ParameterId, ParameterValue, Restore)>, String> {
        let Some((balance, _)) = self.balance.as_ref() else {
            return Ok(None);
        };
        let (parameter, value) = match param {
            TrackParam::Volume => (
                parameters::BALANCE_LEVEL,
                synth_engine_v2::quantities::Amplitude::new(value.as_f32())
                    .map(ParameterValue::from_amplitude)
                    .map_err(|error| error.to_string())?,
            ),
            TrackParam::Pan => (
                parameters::BALANCE_PAN,
                synth_engine_v2::controller::BipolarLevel::new(value.to_bipolar().as_f32())
                    .map(ParameterValue::from_bipolar)
                    .map_err(|error| error.to_string())?,
            ),
            TrackParam::Mute => (
                parameters::BALANCE_MUTE,
                if value.as_f32() >= 0.5 {
                    ParameterValue::ONE
                } else {
                    ParameterValue::ZERO
                },
            ),
            TrackParam::Pitch => return Ok(None),
        };
        Ok(Some((*balance, parameter, value, Restore::AtSongEnd)))
    }
}

/// One instrument as the performance lowering sees it (`P08-S002`).
pub(super) struct InstrumentPerformance<'a> {
    pub id: InstrumentId,
    /// The **instrument's** own name, which is what `ProjectSubject::Instrument` documents
    /// its `name` to be. An earlier revision passed the song's, so a diagnostic about an
    /// instrument named the project instead; an independent review found it.
    pub name: &'a str,
    /// The node its notes play.
    pub gate: NodeId,
    pub targets: &'a AutomationTargets,
    /// The tracks that play it, from [`playing_tracks`]; the ones its balance stage carries
    /// when the plan holds one, and the ones a lane is refused on when it does not.
    pub playing: &'a [TrackId],
}

/// The lane scope a set of instruments and a master imply: each instrument's playing tracks,
/// and whether the plan holds a balance stage for them.
fn lane_scope<'a>(
    declares: &'a dyn Fn(InstrumentId, AutoInstrumentParam) -> Option<LaneLanding>,
    playing: impl Iterator<Item = (InstrumentId, &'a [TrackId], bool)>,
    master: bool,
) -> LaneScope<'a> {
    let mut tracks = Vec::new();
    for (instrument, plays, staged) in playing {
        for track in plays {
            let owner = if !staged {
                TrackOwner::Unstaged(instrument)
            } else if plays.len() == 1 {
                TrackOwner::Owned(instrument)
            } else {
                TrackOwner::Shared(instrument)
            };
            tracks.push((*track, owner));
        }
    }
    LaneScope {
        declares,
        tracks,
        master,
    }
}

/// The most events this project puts in any one render quantum: note edges and the
/// override writes its automation lanes emit, with the restoring writes at the song's end.
///
/// Admission needs this **before** the plan is compiled, and the plan is needed before an
/// event can name a note slot — so the count is taken from the timeline rather than from the
/// events. The notes come from [`note_spans`] and the writes from [`placed_writes`], the same
/// two functions [`lower_project_performance`] reads, so the number admission is told is a
/// count of the same events the renderer is later given. `modules` per instrument is its
/// saved patch, which decides whether a lane has a module to land on at all; `playing` is
/// each instrument's playing tracks, which decides whose stage a track lane writes.
///
/// Returns `None` when the arrangement could not be read; the caller lowers anyway and the
/// refusal surfaces there with its subject intact.
pub(super) fn project_peak(
    instruments: &[(InstrumentId, &[ModuleState], &[TrackId], bool)],
    master: bool,
    song: &Song,
    sample_rate: SampleRate,
) -> Option<EventCount> {
    let mut ignored = Vec::new();
    let mut frames = Vec::new();
    let tempo = lower_tempo(song, sample_rate, &mut ignored).ok()?;
    for (instrument, _, _, _) in instruments {
        let spans = note_spans(*instrument, song, &mut ignored)?;
        for span in &spans {
            for tick in [span.start, span.end] {
                frames.push(tempo.position_of(MusicalTick::new(tick)).ok()?.as_u64());
            }
        }
    }
    let declares = |instrument: InstrumentId, param: AutoInstrumentParam| {
        instruments
            .iter()
            .find(|(id, _, _, _)| *id == instrument)
            .map(|(_, modules, _, _)| AutomationTargets::declared_in(param, modules))
    };
    let scope = lane_scope(
        &declares,
        instruments
            .iter()
            .map(|(id, _, tracks, staged)| (*id, *tracks, *staged)),
        master,
    );
    let lanes = active_lanes(&scope, song, &mut ignored)?;
    let mut restored: Vec<LaneTarget> = Vec::new();
    for write in placed_writes(&lanes, &tempo).ok()? {
        frames.push(write.position);
        let restores = match write.target {
            LaneTarget::Instrument(_, AutoInstrumentParam::Volume | AutoInstrumentParam::Pan)
            | LaneTarget::Master => false,
            LaneTarget::Instrument(..) | LaneTarget::Track(..) => true,
        };
        if restores && !restored.contains(&write.target) {
            restored.push(write.target);
        }
    }
    // One restoring write per touched transient target where the transport stops.
    let end = tempo
        .position_of(MusicalTick::new(song_end(song, &mut ignored)?))
        .ok()?
        .as_u64();
    frames.extend(std::iter::repeat_n(end, restored.len()));
    frames.sort_unstable();

    // The worst case over every anchor phase, counted the way admission counts it: a `Q`-frame
    // window `[first, first + Q)` slid over the sorted edges, rather than a bucket per absolute
    // quantum. Which quantum a frame lands in depends on where the stream is anchored, so a
    // bucketed count answers the wrong question — two edges 25 frames apart across an absolute
    // boundary are one quantum's load after an ordinary seek — and a declaration taken from it
    // would be admitted while its own stream is refused. The squash review found the buckets.
    let quantum = u64::from(synth_engine_v2::time::QUANTUM_FRAMES);
    let mut peak = 0_usize;
    let mut end = 0_usize;
    for (start, first) in frames.iter().copied().enumerate() {
        if end < start {
            end = start;
        }
        while end < frames.len() && frames[end].saturating_sub(first) < quantum {
            end += 1;
        }
        peak = peak.max(end - start);
    }
    Some(EventCount::measured(
        u32::try_from(peak).unwrap_or(u32::MAX),
    ))
}

/// `project_peak` for one instrument lowered on its own, with its playing tracks read
/// from the song, no balance stage and no master.
pub fn peak_events_per_quantum(
    instrument: InstrumentId,
    modules: &[ModuleState],
    song: &Song,
    sample_rate: SampleRate,
) -> Option<EventCount> {
    let mut ignored = Vec::new();
    let tracks = playing_tracks(instrument, song, &mut ignored)
        .ok()
        .flatten()
        .map(|playing| playing.tracks)
        .unwrap_or_default();
    project_peak(
        &[(instrument, modules, &tracks, false)],
        false,
        song,
        sample_rate,
    )
}

/// Lower a song's arrangement into events that play one instrument's `gate`, on a plan
/// lowered without a master.
///
/// `gate` is the node a note plays, which `SOUND-INV-016` makes the node's own choice rather
/// than the caller's: only a kind declaring a note control resolves, and
/// [`CompiledPlan::resolve_note`] is what refuses one that does not. The playing tracks are
/// read from the song, so a track lane on one of them is refused by name where `targets`
/// holds no balance stage rather than dropped as a silent track's.
pub fn lower_performance(
    instrument: InstrumentId,
    instrument_name: &str,
    song: &Song,
    plan: &CompiledPlan,
    gate: NodeId,
    targets: &AutomationTargets,
    sample_rate: SampleRate,
) -> LoweredPerformance {
    let mut ignored = Vec::new();
    let playing = playing_tracks(instrument, song, &mut ignored)
        .ok()
        .flatten()
        .map(|playing| playing.tracks)
        .unwrap_or_default();
    lower_project_performance(
        song,
        plan,
        &[InstrumentPerformance {
            id: instrument,
            name: instrument_name,
            gate,
            targets,
            playing: &playing,
        }],
        None,
        sample_rate,
    )
}

/// Lower a song's arrangement into the events a whole project's plan renders (`P08-S002`):
/// every instrument's notes on its own gate, every lane V1 runs on the target it names, and
/// the restoring writes where V1's transport stops.
#[allow(
    clippy::too_many_lines,
    reason = "one walk over the song, instrument by instrument"
)]
pub(super) fn lower_project_performance(
    song: &Song,
    plan: &CompiledPlan,
    instruments: &[InstrumentPerformance<'_>],
    master: Option<NodeId>,
    sample_rate: SampleRate,
) -> LoweredPerformance {
    let mut diagnostics = Vec::new();

    let tempo = match lower_tempo(song, sample_rate, &mut diagnostics) {
        Ok(tempo) => tempo,
        Err(reason) => {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Project,
                LoweringReason::UnsupportedParameterValue { value: reason },
            ));
            return refused(diagnostics);
        }
    };

    let mut events: Vec<OfflineEvent> = Vec::new();
    let mut last_frame = 0_u64;
    for instrument in instruments {
        let Some(slot) = plan.resolve_note(instrument.gate) else {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Instrument {
                    instrument: instrument.id,
                    name: instrument.name.to_owned(),
                },
                LoweringReason::OwnedByLaterPhase {
                    capability: "a voice patch whose graph declares no node a note can play",
                    owner: "Phase 6, with the voice-instantiation model",
                },
            ));
            return refused(diagnostics);
        };
        let Some(spans) = note_spans(instrument.id, song, &mut diagnostics) else {
            return refused(diagnostics);
        };

        // Velocity is V1's since ADR-0059: the envelope lowers with its own sensitivity and
        // the instrument's amp sensitivity lowers to a velocity scaler, so a note renders at
        // V1's product of the two and the marker this site raised — "V1's two velocity
        // sensitivities and how they compose" — is discharged. `P04-R001` closes with it.

        // A second difference, and it is **not** an overlap of gates, which lower since
        // `P08-S003`. What remains is that V1 gives each note its own voice through its
        // release, while V2 frees a note's identity index at its off edge and counts the
        // plan's instances over open gates, so a later note may take an instance whose release
        // still rings and retrigger it. The diagnostic names that **shape** rather than
        // asserting a ringing release in any particular arrangement: whether one actually
        // rings depends on the envelope's release against the gap, which this lowerer does not
        // compute — an independent review caught the stronger wording. Raised once per
        // instrument, because it is a property of how the instances are counted.
        if spans.len() > 1 {
            diagnostics.push(LoweringDiagnostic::unrepresented(
                ProjectSubject::Instrument {
                    instrument: instrument.id,
                    name: instrument.name.to_owned(),
                },
                LoweringReason::OwnedByLaterPhase {
                    capability: "two or more notes through one island, where V1 keeps a \
                                 voice per note through its release while V2 frees a note's \
                                 index at its off edge and a later note may retrigger an \
                                 instance whose release still rings",
                    owner: "Phase 6, with the voice allocator",
                },
            ));
        }

        // In V1's order: by tick, a tick's note-ons before its releases, and each in the order
        // V1 emits it. A tempo map is monotone, so this is frame order too, and the stable
        // sort at the end keeps it among events that share a frame — which the newest-first
        // pairing depends on wherever two ticks round to one sample (`v1_voices`).
        let mut edges: Vec<(u64, bool, usize, Span)> =
            Vec::with_capacity(spans.len().saturating_mul(2));
        for (order, span) in spans.iter().copied().enumerate() {
            edges.push((span.start, false, order, span));
            edges.push((span.end, true, order, span));
        }
        edges.sort_unstable_by_key(|(tick, release, order, _)| (*tick, *release, *order));
        for (tick, release, _, span) in edges {
            let payload = if release {
                CompiledPayload::NoteOff {
                    slot,
                    key: span.key,
                }
            } else {
                CompiledPayload::NoteOn {
                    slot,
                    key: span.key,
                    velocity: span.velocity,
                }
            };
            match tempo.position_of(MusicalTick::new(tick)) {
                Ok(position) => {
                    let frame = position.as_u64();
                    last_frame = last_frame.max(frame);
                    events.push(OfflineEvent::new(SampleTime::new(frame), payload));
                }
                Err(error) => {
                    diagnostics.push(LoweringDiagnostic::refused(
                        ProjectSubject::Note {
                            pattern: span.pattern,
                            note: span.note,
                        },
                        LoweringReason::UnsupportedParameterValue {
                            value: error.to_string(),
                        },
                    ));
                    return refused(diagnostics);
                }
            }
        }
    }

    // The arrangement occupies the song as V1 bounds it, not only up to its last release: a
    // trailing rest, or a section drawn past the last placement, is silence V1 renders and
    // this render would otherwise omit. The same `calculate_length` that clips a release
    // above is what extends the frame count here — and it is where V1's transport stops,
    // which the automation below needs.
    let Some(song_end) = song_end(song, &mut diagnostics) else {
        return refused(diagnostics);
    };
    let end_frame = match tempo.position_of(MusicalTick::new(song_end)) {
        Ok(position) => position.as_u64(),
        Err(error) => {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Project,
                LoweringReason::UnsupportedParameterValue {
                    value: error.to_string(),
                },
            ));
            return refused(diagnostics);
        }
    };
    last_frame = last_frame.max(end_frame);

    // `P07-S002b`, `P08-S002`: the automation lanes, as override writes. Every emission V1
    // makes lands as one `SetParameter` on the declared control's slot, at the emission's
    // own position; the renderer composes it through the slot and reads it at the boundary
    // that follows.
    let declares = |id: InstrumentId, param: AutoInstrumentParam| {
        instruments
            .iter()
            .find(|instrument| instrument.id == id)
            .map(|instrument| instrument.targets.declares(param))
    };
    let scope = lane_scope(
        &declares,
        instruments.iter().map(|instrument| {
            (
                instrument.id,
                instrument.playing,
                instrument.targets.balance.is_some(),
            )
        }),
        master.is_some(),
    );
    let Some(lanes) = active_lanes(&scope, song, &mut diagnostics) else {
        return refused(diagnostics);
    };
    let writes = match placed_writes(&lanes, &tempo) {
        Ok(writes) => writes,
        Err(diagnostic) => {
            diagnostics.push(*diagnostic);
            return refused(diagnostics);
        }
    };
    // Each touched transient slot with its prepared base, for the restoring write below.
    let mut touched: Vec<(ParameterSlot, ParameterValue)> = Vec::new();
    for write in writes {
        let subject = || ProjectSubject::Pattern {
            pattern: write.pattern,
            name: song
                .pattern(write.pattern)
                .map(|pattern| pattern.name.clone())
                .unwrap_or_default(),
        };
        let resolved = match write.target {
            LaneTarget::Instrument(id, param) => instruments
                .iter()
                .find(|instrument| instrument.id == id)
                .map_or(Ok(Vec::new()), |instrument| {
                    instrument.targets.override_value(param, write.value)
                }),
            LaneTarget::Track(track, param) => instruments
                .iter()
                .find(|instrument| instrument.targets.carries(track))
                .map_or(Ok(Vec::new()), |instrument| {
                    instrument
                        .targets
                        .track_value(param, write.value)
                        .map(|write| write.into_iter().collect())
                }),
            // V1's `apply_global_automation`: `value.clamp(0.0, 2.0)`, set and never
            // restored.
            LaneTarget::Master => match master {
                Some(trim) => synth_engine_v2::quantities::Amplitude::new(
                    write.value.as_f32().clamp(0.0, 2.0),
                )
                .map(|level| {
                    vec![(
                        trim,
                        parameters::TRIM_LEVEL,
                        ParameterValue::from_amplitude(level),
                        Restore::Never,
                    )]
                })
                .map_err(|error| error.to_string()),
                None => Ok(Vec::new()),
            },
        };
        // One emission may land on several nodes (`P08-S004`): the channel's fader and every
        // post-fader send's copy of it. An empty list is V1's no-op: no module of the type,
        // so the lane is inert there and here.
        let writes = match resolved {
            Ok(writes) => writes,
            Err(value) => {
                diagnostics.push(LoweringDiagnostic::refused(
                    subject(),
                    LoweringReason::UnsupportedParameterValue { value },
                ));
                return refused(diagnostics);
            }
        };
        for (node, parameter, value, restore) in writes {
            // Every lowered kind declares its targets as controls, so a plan that compiled
            // addresses each; a refusal here rather than a skip, so a declaration that
            // narrows is found rather than silenced.
            let Some(slot) = plan.resolve_parameter(node, parameter) else {
                diagnostics.push(LoweringDiagnostic::refused(
                    subject(),
                    LoweringReason::UnsupportedParameterValue {
                        value: format!(
                            "{} addresses a control the plan does not declare",
                            write.target.display_name()
                        ),
                    },
                ));
                return refused(diagnostics);
            };
            events.push(OfflineEvent::new(
                SampleTime::new(write.position),
                CompiledPayload::SetParameter { slot, value },
            ));
            if restore == Restore::AtSongEnd && !touched.iter().any(|(known, _)| *known == slot) {
                // The compiled base is the prepared value, which is the authored one.
                let Some(base) = plan
                    .parameter_targets()
                    .get(slot.index())
                    .map(|target| target.base)
                else {
                    diagnostics.push(LoweringDiagnostic::refused(
                        subject(),
                        LoweringReason::UnsupportedParameterValue {
                            value: format!(
                                "{} resolves to a slot the plan's target table does not hold",
                                write.target.display_name()
                            ),
                        },
                    ));
                    return refused(diagnostics);
                };
                touched.push((slot, base));
            }
        }
    }
    // V1 clears every transient override when its transport stops, and the offline
    // renderers stop it at the song's end before the tail. The tail hears the authored
    // values there, so it hears them here: one write of the prepared base per touched slot.
    // Pushed after every lane write, so at an equal position the stable sort below keeps the
    // restore last.
    for (slot, base) in touched {
        events.push(OfflineEvent::new(
            SampleTime::new(end_frame),
            CompiledPayload::SetParameter { slot, value: base },
        ));
    }

    // Ascending, as the offline renderer requires. Each instrument's edges are already in
    // V1's tick order, but the lane writes follow every note and the next instrument's
    // edges follow this one's. Stable, so events at one position keep the order they were
    // emitted in: an instrument's edges in V1's order — a tick's note-ons before its
    // releases, which both a note whose two edges round to one sample and the newest-first
    // pairing depend on — a note's edges before the lane
    // writes at its tick, the restoring writes after everything, and one instrument's edges
    // before the next's, which [`peak_concurrency`] covers by counting a tie as an overlap.
    events.sort_by_key(OfflineEvent::time);

    LoweredPerformance {
        events,
        frames: FrameCount::new(last_frame),
        diagnostics,
    }
}

/// Where the song ends, in ticks, as V1 decides it.
///
/// Read through `Song::calculate_length` rather than recomputed, for the usual reason: a copy
/// would keep agreeing with an old V1. One check precedes the call, because that function adds
/// a placement's start to its length unchecked and a persisted start near `u64::MAX` would
/// overflow inside it — and a lowerer has no business panicking on a value it can refuse by
/// name first. A section's end saturates in V1 and needs no guard.
fn song_end(song: &Song, diagnostics: &mut Vec<LoweringDiagnostic>) -> Option<u64> {
    for placement in song.arrangement() {
        let Some(pattern) = song.pattern(placement.pattern_id) else {
            // Refused with its subject by the arrangement walk; `calculate_length` skips it.
            continue;
        };
        let length = placement.effective_length(pattern.length);
        if placement.start.0.checked_add(u64::from(length.0)).is_none() {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Pattern {
                    pattern: placement.pattern_id,
                    name: pattern.name.clone(),
                },
                LoweringReason::UnsupportedParameterValue {
                    value: "the placement's end does not fit".to_owned(),
                },
            ));
            return None;
        }
    }
    Some(song.calculate_length().0)
}

/// The song's tempo map, in V2's terms.
///
/// The two `TempoChange` types carry the same three fields — tick, bpm, and whether the
/// change ramps toward the next — so the *fields* translate one to one. The ramp's **law** does
/// not: V1 ramps the tempo number linearly in tick space and integrates its reciprocal, V2
/// ramps the beat's period (`SOUND-INV-019`, ADR-0049), so every event after a ramp that has
/// a next change to ramp toward lands at a different frame. ADR-0049 accepts that as an
/// intentional semantic change that must map to a comparison category rather than pass as
/// error, so a lowering carrying such a ramp is marked unrepresented here; the squash review
/// found the flag forwarded with no diagnostic. A ramp with nothing after it ramps toward
/// nothing in both engines, and is a step.
pub(super) fn lower_tempo(
    song: &Song,
    sample_rate: SampleRate,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Result<TempoMap, String> {
    let initial = V2Bpm::new(f64::from(song.default_tempo.as_f32())).map_err(|e| e.to_string())?;
    let saved = song.tempo_changes();
    let mut changes = Vec::with_capacity(saved.len());
    let mut ramps_toward_a_change = false;
    for (index, change) in saved.iter().enumerate() {
        let bpm = V2Bpm::new(f64::from(change.bpm.as_f32())).map_err(|e| e.to_string())?;
        let tick = MusicalTick::new(change.tick.0);
        changes.push(if change.ramp {
            ramps_toward_a_change |= index + 1 < saved.len();
            V2TempoChange::ramp(tick, bpm)
        } else {
            V2TempoChange::step(tick, bpm)
        });
    }
    if ramps_toward_a_change {
        diagnostics.push(LoweringDiagnostic::unrepresented(
            ProjectSubject::Project,
            LoweringReason::OwnedByLaterPhase {
                capability: "a tempo ramp, which V1 integrates linearly in tempo and V2 \
                             linearly in beat period, so every event after it moves — \
                             ADR-0049's comparison category",
                owner: "the first A/B consumer, which ADR-0049 has create that category",
            },
        ));
    }
    TempoMap::new(initial, &changes, sample_rate).map_err(|e| e.to_string())
}

/// The outcome of a refusal: no events, no length, and the diagnostics that say why.
fn refused(diagnostics: Vec<LoweringDiagnostic>) -> LoweredPerformance {
    LoweredPerformance {
        events: Vec::new(),
        frames: FrameCount::new(0),
        diagnostics,
    }
}

/// Every saved track field, with its disposition stated exactly once.
///
/// Destructured **without** `..`, so a new field on `SequencerTrack` is a compile error here
/// rather than a silent difference in the render — the same mechanism, and for the same reason,
/// as `render::instrument_state_dispositions`.
///
/// Returns whether lowering may continue.
fn track_dispositions(
    track: &synth_sequencer::SequencerTrack,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> bool {
    let synth_sequencer::SequencerTrack {
        // Represented: the identity a diagnostic subject and the placement filter are built on.
        id,
        name,
        // Metadata. Never reaches audio in either engine.
        description: _,
        color: _,
        // Represented: this is what decides whose notes a lowering carries.
        instrument: _,
        // Lowered onto the balance stage by `playing_tracks` (`P08-S002`), for a track that
        // plays a note: V1 applies `auto.volume.unwrap_or(track.volume)` and the same for pan
        // to every voice the track plays, and the stage carries both under V1's own balance
        // law. A track that plays nothing has no voice for them to reach.
        volume: _,
        pan: _,
        // Represented: both decide what is lowered at all, above.
        mute: _,
        solo: _,
        // One variant today, `Polyphonic`, and it is `#[default]`. Matched exhaustively rather
        // than compared, so a second variant — a mono-voice mode would change note behaviour —
        // becomes a compile error here instead of a silent difference.
        mode,
        // Handled where the return buses they target are, in `render::project_diagnostics`: an
        // enabled send at a non-zero level is refused there, naming this track.
        sends: _,
    } = track;

    match mode {
        synth_sequencer::TrackMode::Polyphonic => {}
    }
    let _ = (id, name, diagnostics);
    true
}
