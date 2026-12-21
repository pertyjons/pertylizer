//! Grid notes retain authored details. Pattern preview only accepts plain notes.
use synth_core_v2::MidiNote;
use synth_project_v2::{
    authoring::{
        operations::{NoteDraft, PatternDraft},
        revision::ProjectSnapshot,
    },
    automation::SongTick,
    identity::{NoteId, PatternId},
    notes::{ClipTick, NoteVelocity, TickSpan},
    patterns::{ClipLength, Pattern},
};

pub(super) const TEMPO: synth_core_v2::Bpm = synth_core_v2::Bpm::DEFAULT;
pub(super) const BEATS: u8 = 4;
pub(super) const STEPS: u8 = BEATS * 4;
pub(super) const STEP: TickSpan = TickSpan::new(SongTick::TICKS_PER_QUARTER / 4);
pub(super) const BAR: TickSpan = TickSpan::new(SongTick::TICKS_PER_QUARTER * BEATS as u64);
pub(super) const LOW: MidiNote = MidiNote::C4;
pub(super) const HIGH: MidiNote = match MidiNote::new(LOW.as_u8() + 12) {
    Ok(note) => note,
    Err(_) => panic!("C5 is a valid MIDI note"),
};

pub(super) fn empty() -> Result<PatternDraft, crate::document::Error> {
    Ok(PatternDraft {
        name: "One bar".into(),
        description: String::new(),
        length: ClipLength::try_from(BAR.as_u64())?,
        notes: Vec::new(),
        note_graph: None,
    })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Tone {
    pub start: ClipTick,
    pub length: TickSpan,
    pub pitch: MidiNote,
    pub velocity: NoteVelocity,
}
impl Tone {
    pub fn end(self) -> ClipTick {
        ClipTick::new(self.start.as_u64().saturating_add(self.length.as_u64()))
    }
    pub fn draft(self) -> NoteDraft {
        NoteDraft {
            start: self.start,
            duration: Some(self.length),
            pitch: self.pitch,
            velocity: self.velocity,
            legato: false,
            glide: None,
            expression: None,
            ornament: None,
            note_graph: None,
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Bar {
    pub id: PatternId,
    pub length: TickSpan,
    pub poly: bool,
    pub notes: Vec<(NoteId, Tone)>,
    details: std::collections::BTreeMap<NoteId, synth_project_v2::notes::Note>,
}
impl Bar {
    pub fn read(snapshot: &ProjectSnapshot, id: PatternId) -> Result<Self, &'static str> {
        let pattern = Self::pattern(snapshot, id)?;
        if pattern.note_graph.is_some() || pattern.notes.iter().any(|n| n.note_graph.is_some()) {
            return Err("Use Arrangement playback to hear Note Grid processing");
        }
        let bar = Self::from_pattern(pattern)?;
        if !bar.details.is_empty() {
            return Err("Pattern preview requires plain notes. Advanced notes are preserved");
        }
        Ok(bar)
    }
    pub fn grid(snapshot: &ProjectSnapshot, id: PatternId) -> Result<Self, &'static str> {
        Self::from_pattern(Self::pattern(snapshot, id)?)
    }
    fn pattern(snapshot: &ProjectSnapshot, id: PatternId) -> Result<&Pattern, &'static str> {
        snapshot
            .document()
            .data()
            .patterns
            .iter()
            .find(|p| p.id == id)
            .ok_or("Pattern removed")
    }
    pub fn replacement(&self, id: NoteId, tone: Tone) -> NoteDraft {
        let mut draft = tone.draft();
        if let Some(old) = self.details.get(&id) {
            draft.legato = old.legato;
            draft.glide.clone_from(&old.glide);
            draft.expression.clone_from(&old.expression);
            draft.ornament.clone_from(&old.ornament);
            draft.note_graph = old.note_graph;
        }
        draft
    }
    pub(super) fn from_pattern(p: &Pattern) -> Result<Self, &'static str> {
        if p.length.as_u64() == 0
            || p.length.as_u64() > BAR.as_u64() * 4096
            || !p.automation.is_empty()
            || !p.node_slots.is_empty()
        {
            return Err("Choose a plain pattern of up to 4096 bars");
        }
        let mut bar = Self {
            id: p.id,
            length: TickSpan::new(p.length.as_u64()),
            poly: true,
            notes: Vec::new(),
            details: Default::default(),
        };
        for n in &p.notes {
            if n.legato
                || n.glide.is_some()
                || n.expression.is_some()
                || n.ornament.is_some()
                || n.note_graph.is_some()
            {
                bar.details.insert(n.id, n.clone());
            }
            let tone = Tone {
                start: n.start,
                length: n.duration.ok_or("Explicit note lengths required")?,
                pitch: n.pitch,
                velocity: n.velocity,
            };
            if tone.length.as_u64() == 0 || tone.end().as_u64() > bar.length.as_u64() {
                return Err("Note outside pattern");
            }

            bar.notes.push((n.id, tone));
        }
        bar.notes.sort_by_key(|(_, n)| n.start);
        let mut ends = [ClipTick::new(0); 128];
        let mut last = ClipTick::new(0);
        bar.poly = false;
        for (_, n) in &bar.notes {
            let end = &mut ends[usize::from(n.pitch.as_u8())];
            if *end > n.start {
                return Err("Overlapping notes at the same pitch require separate lanes");
            }
            *end = n.end();
            bar.poly |= last > n.start;
            last = last.max(*end);
        }
        Ok(bar)
    }
    pub fn check(&self, tone: Tone, replacing: Option<NoteId>) -> Result<(), &'static str> {
        if tone.length.as_u64() == 0 || tone.end().as_u64() > self.length.as_u64() {
            return Err("Keep notes inside the pattern");
        }
        if self.notes.iter().any(|(id, n)| {
            Some(*id) != replacing
                && (!self.poly || n.pitch == tone.pitch)
                && tone.start < n.end()
                && n.start < tone.end()
        }) {
            return Err("Enable Poly for chords. Overlaps at the same pitch are unavailable");
        }
        Ok(())
    }
}

/// Both editors display one-based bars and beats with a zero-based tick offset.
pub(super) fn interval_label(start: TickSpan, length: TickSpan) -> String {
    let beat = SongTick::TICKS_PER_QUARTER;
    let position = |ticks: u64| {
        format!(
            "{}.{}.{:03}",
            ticks / BAR.as_u64() + 1,
            ticks % BAR.as_u64() / beat + 1,
            ticks % beat
        )
    };
    let duration = if length.as_u64().is_multiple_of(BAR.as_u64()) {
        let bars = length.as_u64() / BAR.as_u64();
        format!("{bars} bar{}", if bars == 1 { "" } else { "s" })
    } else {
        format!("{} ticks", length.as_u64())
    };
    format!(
        "{} → {}  ·  {duration}",
        position(start.as_u64()),
        position(start.as_u64().saturating_add(length.as_u64()))
    )
}
