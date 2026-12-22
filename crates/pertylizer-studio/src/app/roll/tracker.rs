//! A vertical viewport over the same editor. The index points into one revision of the shared projection.
use super::*;
use std::collections::BTreeMap;
use synth_project_v2::editor::VoiceLaneIndex;
mod input;
mod navigation;
mod paint;

const ROW: f32 = 23.;
const GUTTER: f32 = 76.;
const VOICE: f32 = 222.;

#[derive(Default)]
struct Voices {
    columns: Vec<BTreeMap<ClipTick, (NoteId, usize)>>,
    attacks: BTreeMap<ClipTick, Vec<usize>>,
}

impl Voices {
    fn build(bar: &Bar, spacing: TickSpan) -> Self {
        let hints: BTreeMap<_, _> = bar
            .source
            .document()
            .data()
            .editor
            .note_lanes
            .iter()
            .map(|h| (h.note, usize::from(h.lane.as_u8())))
            .collect();
        let mut voices = Self::default();
        // Reserve non-conflicting explicit intervals first, then fill their gaps.
        // Two attacks in one display row take distinct columns even if disjoint.
        let mut ends: Vec<BTreeMap<ClipTick, ClipTick>> = Vec::new();
        let mut pending = Vec::new();
        for (index, &(id, tone)) in bar.notes.iter().enumerate() {
            let at = anchor(tone.start, spacing);
            if let Some(&v) = hints.get(&id) {
                if v >= ends.len() {
                    ends.resize_with(v + 1, BTreeMap::new);
                }
                if ends[v]
                    .last_key_value()
                    .is_none_or(|(&start, &end)| start < at && end <= tone.start)
                {
                    ends[v].insert(at, tone.end());
                    voices.insert(v, at, id, index);
                    continue;
                }
            }
            pending.push((id, tone, index));
        }
        for (id, tone, index) in pending {
            let at = anchor(tone.start, spacing);
            let v = ends
                .iter()
                .position(|lane| {
                    lane.range(..=at)
                        .next_back()
                        .is_none_or(|(&start, &end)| start < at && end <= tone.start)
                        && lane
                            .range(at..)
                            .next()
                            .is_none_or(|(&next, _)| tone.end() <= next)
                })
                .unwrap_or(ends.len());
            if v == ends.len() {
                ends.push(BTreeMap::new());
            }
            ends[v].insert(at, tone.end());
            voices.insert(v, at, id, index);
        }
        for (voice, lane) in voices.columns.iter().enumerate() {
            for at in lane.keys() {
                voices.attacks.entry(*at).or_default().push(voice);
            }
        }
        voices
    }
    fn insert(&mut self, voice: usize, at: ClipTick, id: NoteId, index: usize) {
        if self.columns.len() <= voice {
            self.columns.resize_with(voice + 1, BTreeMap::new);
        }
        self.columns[voice].insert(at, (id, index));
    }
    fn locate(&self, bar: &Bar, id: NoteId, spacing: TickSpan) -> Option<(ClipTick, usize)> {
        let at = anchor(bar.note(id).ok()?.start, spacing);
        Some((
            at,
            self.columns
                .iter()
                .position(|lane| lane.get(&at).is_some_and(|(key, _)| *key == id))?,
        ))
    }
}
fn anchor(tick: ClipTick, spacing: TickSpan) -> ClipTick {
    ClipTick::new(tick.as_u64() / spacing.as_u64() * spacing.as_u64())
}

/// Native levels are finite and normalized, so equality is reflexive.
#[derive(Clone, Copy, PartialEq)]
struct Level(NoteVelocity);
impl Eq for Level {}

#[derive(Clone)]
pub(super) struct Settings {
    pub enabled: Signal<bool>,
    record: Signal<bool>,
    octave: Signal<MidiNote>,
    velocity: Signal<Level>,
    length: Signal<TickSpan>,
    advance: Signal<TickSpan>,
    pub spacing: Signal<Option<TickSpan>>,
    pub compact: Signal<bool>,
    pub hex: Signal<bool>,
    pub map: Signal<bool>,
}
impl Settings {
    pub fn new(ui: &Runtime, enabled: Signal<bool>) -> Self {
        Self {
            enabled,
            record: ui.signal(false),
            octave: ui.signal(LOW),
            velocity: ui.signal(Level(NoteVelocity::new(UnitValue::MAX))),
            length: ui.signal(STEP),
            advance: ui.signal(STEP),
            spacing: ui.signal(None),
            compact: ui.signal(false),
            hex: ui.signal(true),
            map: ui.signal(true),
        }
    }
    pub fn tools(
        &self,
        ui: &impl pert_ui::StateOwner,
        prefix: &str,
    ) -> Result<Element, RuntimeError> {
        use pert_ui::{Choice, InlineSelect, Toggle};
        let lengths = || {
            [
                ("1/32", 120),
                ("1/16", 240),
                ("1/8", 480),
                ("1/4", 960),
                ("1/2", 1920),
            ]
        };
        let ticks = || lengths().map(|(name, n)| Choice::new(TickSpan::new(n), name));
        let pitches = (1..=8)
            .map(|octave| MidiNote::new((octave + 1) * 12).map(|n| Choice::new(n, note_name(n))))
            .collect::<Result<Vec<_>, _>>()
            .map_err(pert_ui::ApplicationError::new)?;
        let levels = [32u8, 64, 80, 96, 112, 127]
            .into_iter()
            .map(|v| {
                UnitValue::try_from(f32::from(v) / 127.)
                    .map(|u| Choice::new(Level(NoteVelocity::new(u)), v.to_string()))
            })
            .collect::<Result<Vec<_>, _>>()
            .map_err(pert_ui::ApplicationError::new)?;
        let tools = Row::new([
            Toggle::new(self.record.clone(), "Step Record").key(format!("{prefix}-step-record")),
            InlineSelect::new(ui, self.octave.clone(), pitches)
                .map_err(pert_ui::ApplicationError::new)?
                .label("Base")
                .key("octave"),
            InlineSelect::new(ui, self.velocity.clone(), levels)
                .map_err(pert_ui::ApplicationError::new)?
                .label("Vel")
                .key("velocity"),
            InlineSelect::new(ui, self.length.clone(), ticks())
                .map_err(pert_ui::ApplicationError::new)?
                .label("Length")
                .key("length"),
            InlineSelect::new(
                ui,
                self.advance.clone(),
                std::iter::once(Choice::new(TickSpan::new(0), "Stay")).chain(ticks()),
            )
            .map_err(pert_ui::ApplicationError::new)?
            .label("Advance")
            .key("advance"),
            InlineSelect::new(
                ui,
                self.spacing.clone(),
                std::iter::once(Choice::new(None, "Project"))
                    .chain(lengths().map(|(name, n)| Choice::new(Some(TickSpan::new(n)), name))),
            )
            .map_err(pert_ui::ApplicationError::new)?
            .label("Rows")
            .key("spacing"),
            Toggle::new(self.hex.clone(), "Hex").key(format!("{prefix}-hex")),
            Toggle::new(self.compact.clone(), "Compact").key("compact"),
        ])
        .key("step-tools");
        Ok(panels::toolbar(tools, "tracker-actions"))
    }
}

pub(super) struct Tracker {
    pub enabled: bool,
    spacing: TickSpan,
    lanes: Voices,
    cursor: ClipTick,
    voice: usize,
    field: usize,
    // Viewport columns, independent of the identities of notes currently displayed.
    folded: BTreeSet<usize>,
    origin: Option<(ClipTick, usize)>,
    first: usize,
    left: usize,
    rows: std::cell::Cell<usize>,
    columns: std::cell::Cell<usize>,
    width: std::cell::Cell<f32>,
    pub compact: bool,
    pub hex: bool,
    pub show_map: bool,
    nav: navigation::Navigation,
    digits: String,
    pub(super) pending: Option<input::Chord>,
}
impl Default for Tracker {
    fn default() -> Self {
        Self {
            enabled: false,
            spacing: STEP,
            lanes: Voices::default(),
            cursor: ClipTick::new(0),
            voice: 0,
            field: 0,
            folded: BTreeSet::new(),
            origin: None,
            first: 0,
            left: 0,
            rows: std::cell::Cell::new(1),
            columns: std::cell::Cell::new(1),
            width: std::cell::Cell::new(VOICE),
            compact: false,
            hex: true,
            show_map: true,
            nav: navigation::Navigation::default(),
            digits: String::new(),
            pending: None,
        }
    }
}
impl Tracker {
    pub fn cancel(&mut self) {
        self.pending = None;
        self.origin = None;
        self.cancel_navigation();
        self.digits.clear();
    }
    pub fn follow(&mut self, at: ClipTick) {
        self.first =
            ((at.as_u64() / self.spacing.as_u64()) as usize).saturating_sub(self.rows.get() / 2);
    }
    // Layout can grow without an input event. Always use the visible origin
    // for drawing, hit testing and the next scroll gesture.
    fn top(&self, bar: &Bar) -> usize {
        self.first
            .min(self.count(bar).saturating_sub(self.rows.get()))
    }
    fn extent(&self) -> usize {
        self.lanes
            .columns
            .len()
            .max(self.voice + 1)
            .max(self.columns.get())
    }
    fn available(&self) -> f32 {
        self.nav.size.get().map_or_else(
            || self.width.get() * self.columns.get() as f32,
            |size| (size.width() - GUTTER - self.nav.metrics.get().lane()).max(1.),
        )
    }
    // Count backwards so folding an earlier voice never pushes a visible
    // target off screen or leaves a blank strip at the right scroll limit.
    fn aligned_left(&self, end: usize) -> usize {
        let mut room = self.available();
        let count = (0..end)
            .rev()
            .take_while(|&v| {
                room -= self.voice_width(v);
                room >= -0.01
            })
            .count();
        end.saturating_sub(count.max(1))
    }
    fn max_left(&self) -> usize {
        self.aligned_left(self.extent())
    }
    fn leftmost(&self) -> usize {
        self.left.min(self.max_left())
    }
    fn compact_voice(&self, voice: usize) -> bool {
        self.compact || self.folded.contains(&voice)
    }
    fn voice_width(&self, voice: usize) -> f32 {
        if self.compact_voice(voice) {
            self.width.get().min(62.)
        } else {
            self.width.get()
        }
    }
    fn visible(&self) -> impl Iterator<Item = (usize, f32, f32)> + '_ {
        let end = GUTTER + self.available();
        (self.leftmost()..=self.max_voice()).scan(GUTTER, move |x, v| {
            let w = self.voice_width(v);
            let start = *x;
            *x += w;
            (*x <= end + 0.01).then_some((v, start, w))
        })
    }
    fn field_x(&self, voice: usize, field: usize) -> f32 {
        if field == 0 {
            return 0.;
        }
        if self.compact_voice(voice) || field >= paint::OFFSETS.len() {
            self.voice_width(voice)
        } else {
            paint::OFFSETS[field] * (self.width.get() / VOICE)
        }
    }
    pub fn resize(&self, size: Size, metrics: pert_ui::ScrollbarMetrics) {
        self.nav.size.set(Some(size));
        self.nav.metrics.set(metrics);
        self.rows
            .set(((size.height() / ROW) as usize).saturating_sub(1).max(1));
        let width = (size.width() - GUTTER - metrics.lane()).max(1.);
        self.width.set(if self.compact {
            62_f32.min(width)
        } else {
            VOICE.min(width)
        });
        self.columns
            .set(((width / self.width.get()) as usize).max(1));
    }
    fn reveal(&mut self) {
        let row = (self.cursor.as_u64() / self.spacing.as_u64()) as usize;
        self.first = self
            .first
            .clamp((row + 1).saturating_sub(self.rows.get()), row);
        self.left = self
            .leftmost()
            .clamp(self.aligned_left(self.voice + 1), self.voice);
    }
    pub fn select(&mut self, bar: &Bar, marked: &BTreeSet<NoteId>) {
        self.origin = None;
        self.digits.clear();
        if let Some((tick, v)) = marked
            .iter()
            .find_map(|&id| self.lanes.locate(bar, id, self.spacing))
        {
            self.cursor = tick;
            self.voice = v;
        }
        self.reveal();
    }
    fn count(&self, bar: &Bar) -> usize {
        bar.length.as_u64().div_ceil(self.spacing.as_u64()) as usize
    }
    fn tick(&self, row: usize) -> ClipTick {
        ClipTick::new(row as u64 * self.spacing.as_u64())
    }
    fn range_ids(&self) -> BTreeSet<NoteId> {
        if self.origin.is_none() {
            return self.current().into_iter().collect();
        }
        let end = anchor(self.cursor, self.spacing);
        let (start, v) = self.origin.unwrap_or((end, self.voice));
        self.lanes
            .columns
            .iter()
            .enumerate()
            .filter(|(i, _)| (v.min(self.voice)..=v.max(self.voice)).contains(i))
            .flat_map(|(_, lane)| {
                lane.range(start.min(end)..=start.max(end))
                    .map(|(_, (id, _))| *id)
            })
            .collect()
    }
    fn current(&self) -> Option<NoteId> {
        self.lanes
            .columns
            .get(self.voice)?
            .get(&anchor(self.cursor, self.spacing))
            .map(|(id, _)| *id)
    }
    fn max_voice(&self) -> usize {
        self.lanes.columns.len().max(usize::from(u8::MAX) + 1) - 1
    }
}

impl Tracker {
    pub fn refresh(
        &mut self,
        bar: &Bar,
        spacing: Option<TickSpan>,
        changed: bool,
        switched: bool,
        marked: &BTreeSet<NoteId>,
    ) {
        self.digits.clear();
        let focused = self.current();
        let grid = bar.source.document().data().editor.row_grid;
        let spacing = spacing.unwrap_or(TickSpan::new(grid.ticks_per_row.as_u64()));
        let zoom = self.spacing != spacing;
        self.spacing = spacing;
        self.lanes = Voices::build(bar, spacing);
        if changed {
            self.folded.clear();
            self.first = 0;
            self.left = 0;
            self.voice = 0;
            self.cursor = ClipTick::new(0);
        }
        if self.cursor.as_u64() >= bar.length.as_u64() || zoom {
            self.cursor = anchor(self.cursor, spacing).min(self.tick(self.count(bar) - 1));
            self.reveal();
        }
        if switched || changed {
            self.select(bar, marked);
        } else if let Some((tick, voice)) =
            focused.and_then(|id| self.lanes.locate(bar, id, spacing))
            && (tick != anchor(self.cursor, spacing) || voice != self.voice)
        {
            self.cursor = tick;
            self.voice = voice;
            self.reveal();
        }
        // Never reinterpret an old rectangle against different notes after a move,
        // undo, or spacing change.
        if self.origin.is_some() && (zoom || &self.range_ids() != marked) {
            self.origin = None;
        }
        self.first = self.top(bar);
        self.left = self.leftmost();
        if self.compact_voice(self.voice) {
            self.field = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn viewport_respects_pattern_and_voice_edges() -> Result<(), crate::document::Error> {
        let snapshot = crate::app::arrangement::lab()?.core.snapshot();
        let bar = Bar::grid(&snapshot, snapshot.document().data().patterns[0].id)?;
        let mut t = Tracker::default();
        t.rows.set(t.count(&bar));
        t.follow(t.tick(t.count(&bar) - 1));
        assert_eq!(t.top(&bar), 0);
        t.rows.set(4);
        t.follow(t.tick(t.count(&bar) - 1));
        assert_eq!(t.top(&bar), t.count(&bar) - 4);
        t.columns.set(4);
        t.folded.extend([0, 1]);
        assert_eq!(t.visible().count(), 5);
        t.voice = 4;
        t.reveal();
        assert_eq!(t.leftmost(), 0);
        assert_eq!(t.visible().nth(2), Some((2, GUTTER + 124., VOICE)));
        t.folded.clear();
        t.voice = t.max_voice();
        t.reveal();
        assert_eq!(t.leftmost() + 4, 256);
        t.width.set(100.);
        assert!(t.field_x(0, 3) < 100.);
        assert_eq!(t.field_x(0, 4), 100.);
        Ok(())
    }
}
