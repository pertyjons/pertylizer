//! A single monophonic bar. Both the grid and the preview use this admission check.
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
    sampling::UnitValue,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Tone {
    pub start: ClipTick,
    pub length: TickSpan,
    pub pitch: MidiNote,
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
            velocity: NoteVelocity::new(UnitValue::MAX),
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
    pub notes: Vec<(NoteId, Tone)>,
}
impl Bar {
    pub fn read(snapshot: &ProjectSnapshot, id: PatternId) -> Result<Self, &'static str> {
        let pattern = snapshot
            .document()
            .data()
            .patterns
            .iter()
            .find(|p| p.id == id)
            .ok_or("Pattern removed")?;
        Self::from_pattern(pattern)
    }
    fn from_pattern(p: &Pattern) -> Result<Self, &'static str> {
        if p.length.as_u64() != BAR.as_u64()
            || p.note_graph.is_some()
            || !p.automation.is_empty()
            || !p.node_slots.is_empty()
            || p.notes.len() > usize::from(STEPS)
        {
            return Err("Choose a plain 4/4 bar or use Patterns → New bar");
        }
        let mut bar = Self {
            id: p.id,
            notes: Vec::new(),
        };
        for n in &p.notes {
            if n.velocity.as_unit() != UnitValue::MAX
                || n.legato
                || n.glide.is_some()
                || n.expression.is_some()
                || n.ornament.is_some()
                || n.note_graph.is_some()
            {
                return Err("This preview needs plain full-velocity notes. Try Patterns → New bar");
            }
            let tone = Tone {
                start: n.start,
                length: n.duration.ok_or("Explicit note lengths required")?,
                pitch: n.pitch,
            };
            bar.check(tone, None)?;
            bar.notes.push((n.id, tone));
        }
        bar.notes.sort_by_key(|(_, n)| n.start);
        Ok(bar)
    }
    pub fn check(&self, tone: Tone, replacing: Option<NoteId>) -> Result<(), &'static str> {
        if !(LOW..=HIGH).contains(&tone.pitch)
            || !tone.start.as_u64().is_multiple_of(STEP.as_u64())
            || tone.length.as_u64() == 0
            || !tone.length.as_u64().is_multiple_of(STEP.as_u64())
            || tone.end().as_u64() > BAR.as_u64()
        {
            return Err("Use C4–C5 and whole sixteenths inside the bar");
        }
        if self
            .notes
            .iter()
            .any(|(id, n)| Some(*id) != replacing && tone.start < n.end() && n.start < tone.end())
        {
            return Err("Notes cannot overlap in this monophonic preview");
        }
        Ok(())
    }
}
