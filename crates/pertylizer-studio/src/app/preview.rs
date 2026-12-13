//! Navigable layout examples for trying local panels alongside the global keyboard.
use pert_ui::{
    Icon, RegionLayout, ToolEdge, ToolWindow, ToolWindowLayout, component::*, prelude::*,
};

use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy)]
pub(super) enum Workspace {
    Arrangement,
    Patterns,
    Mixer,
    Notes,
    Modulation,
    Samples,
    Analyze,
}

#[derive(Clone)]
pub(super) struct Navigation {
    pub(super) root: Rc<RefCell<Option<WidgetId>>>,
    pub(super) status: Signal<String>,
    pub(super) history: NavigationHistory<String>,
    pub(super) shown: Rc<std::cell::Cell<Option<pert_ui::HistoryEntryId>>>,
}

impl Navigation {
    pub(super) fn visit(&self, key: &str, title: &str) -> Result<(), RuntimeError> {
        self.history.visit(key.to_owned(), title)?;
        self.remember()
    }

    fn remember(&self) -> Result<(), RuntimeError> {
        self.shown
            .set(self.history.current().get()?.map(|entry| entry.id()));
        Ok(())
    }

    pub(super) fn open(
        &self,
        key: &'static str,
        title: &'static str,
    ) -> impl FnMut(&mut EventContext) -> Result<(), RuntimeError> + 'static {
        let nav = self.clone();
        move |cx| {
            let nav = nav.clone();
            cx.defer(move |ui| nav.show(ui, key, title, true))?;
            Ok(())
        }
    }

    pub(super) fn show(
        &self,
        ui: &mut Runtime,
        key: &str,
        title: &str,
        record: bool,
    ) -> Result<(), RuntimeError> {
        let mut reveal = || -> Result<bool, RuntimeError> {
            let Some(root) = self.root.borrow().clone() else {
                return Ok(false);
            };
            let Some(tabs) = ui.find_descendant(&root, "views")? else {
                return Ok(false);
            };
            let Some(target) = ui.find(&tabs, &[key])? else {
                return Ok(false);
            };
            Ok(ui.reveal(&target)?.is_revealed())
        };
        let message = match reveal() {
            Ok(true) => {
                if record {
                    self.visit(key, title)?;
                } else {
                    self.remember()?;
                }
                return self.status.set(String::new());
            }
            Ok(false) => format!("Could not show {title}. Check its window."),
            Err(error) => format!("Could not show {title}. {error}"),
        };
        // Both HistoryNavigator and the shortcuts move before revealing.
        if !record
            && let Some(id) = self.shown.get()
            && self.history.go_to(id)?.is_none()
        {
            return self
                .status
                .set(format!("{message} Previous visit expired."));
        }
        self.status.set(message)
    }

    pub(super) fn navigator(&self, ui: &Runtime) -> Result<Element, RuntimeError> {
        let nav = self.clone();
        Ok(
            HistoryNavigator::new(ui, self.history.clone(), move |cx, entry| {
                let (nav, entry) = (nav.clone(), entry.clone());
                cx.defer(move |ui| nav.show(ui, entry.value(), entry.label(), false))?;
                Ok(())
            })?
            .key("navigator"),
        )
    }
}

impl Workspace {
    pub(super) fn destinations() -> impl Iterator<Item = (&'static str, &'static str)> {
        Self::ALL.into_iter().map(Self::destination).chain([
            ("patch", "Patch Editor"),
            ("parameters", "Project parameters"),
            ("start", "Start"),
        ])
    }

    pub(super) const ALL: [Self; 7] = [
        Self::Arrangement,
        Self::Patterns,
        Self::Mixer,
        Self::Notes,
        Self::Modulation,
        Self::Samples,
        Self::Analyze,
    ];
    pub(super) fn destination(self) -> (&'static str, &'static str) {
        match self {
            Self::Arrangement => ("arrangement", "Arrangement"),
            Self::Patterns => ("piano-roll", "Patterns"),
            Self::Mixer => ("mixer", "Mixer"),
            Self::Notes => ("note-grid", "Note Grid"),
            Self::Modulation => ("mod-grid", "Mod Grid"),
            Self::Samples => ("samples", "Samples"),
            Self::Analyze => ("analyze", "Analyze"),
        }
    }

    pub(super) fn tab(self, ui: &Runtime, nav: &Navigation) -> Result<Tab, RuntimeError> {
        let (id, title) = self.destination();
        let (heading, left, items, right, details, links): (_, _, _, _, _, &[Self]) = match self {
            Self::Arrangement => (
                "Timeline",
                "Patterns",
                "Pad intro\n\nBass verse\n\nLead motif\n\nKick loop",
                "Placement",
                "Pad intro\n\nStart    1:01\nLength    4 bars",
                &[Self::Patterns, Self::Mixer],
            ),
            Self::Patterns => (
                "Piano Roll   /   Pad intro",
                "Patterns",
                "Pad intro\n\nBass verse\n\nLead motif\n\nKick loop",
                "Note",
                "C4\n\nVelocity    96\nLength    1/4",
                &[Self::Notes, Self::Modulation, Self::Arrangement],
            ),
            Self::Mixer => (
                "Channels",
                "Channels",
                "Pad\n\nBass\n\nLead\n\nDrums\n\nMaster",
                "Inserts",
                "Pad\n\nChorus\n\nReverb",
                &[Self::Analyze, Self::Modulation],
            ),
            Self::Notes => (
                "Pad intro   /   Note FX",
                "Note graphs",
                "Pulse sequence\n\nChord spread",
                "Bindings",
                "Pulse sequence\n\nPattern    Pad intro\nPattern    Verse",
                &[Self::Patterns],
            ),
            Self::Modulation => (
                "Pad   /   Filter cutoff",
                "Mod graphs",
                "Cutoff motion\n\nBus ducking",
                "Target",
                "Track    Pad\nFilter 1   /   Cutoff\nAmount    20%",
                &[Self::Patterns, Self::Mixer],
            ),
            Self::Samples => (
                "Strings   /   C4",
                "Samples",
                "Strings C4\n\nStrings G4\n\nKick",
                "Properties",
                "Root    C4\nLoop    On\n\nUsed by\nStrings",
                &[Self::Analyze],
            ),
            Self::Analyze => (
                "Strings   /   C4",
                "Reference",
                "A    Original\n\nB    Filter edit",
                "Render settings",
                "Velocity    96\nDuration    1 s\nTail    2 s",
                &[Self::Samples, Self::Mixer],
            ),
        };
        let mut buttons = vec![Label::new(format!("Preview    ·    {heading}")).key("heading")];
        for &dest in links {
            let (key, name) = dest.destination();
            buttons.push(Link::new(name, nav.open(key, name)).key(format!("open-{key}")));
        }
        let center = match self {
            Self::Arrangement => pert_ui::SplitPane::new(
                pert_ui::SplitAxis::TopBottom,
                Element::new("timeline", self),
                RegionLayout::new()
                    .fixed()
                    .top(Label::new("Piano Roll    /    Pad intro").key("roll-title"))
                    .center(Element::new("embedded-roll", Self::Patterns))
                    .key("detail"),
            )
            .key("timeline-split"),
            Self::Analyze => {
                let compare = ui.signal(true);
                buttons.push(
                    pert_ui::InlineToggle::new(compare.clone(), "Compare with A")
                        .glyph("A")
                        .key("compare"),
                );
                Element::new(
                    "comparison",
                    Comparison {
                        show: compare.read_only(),
                        enabled: true,
                    },
                )
            }
            _ => Element::new("example", self),
        };
        let layout = ToolWindowLayout::new(center)
            .detachable(false)
            .window(
                ToolWindow::new("browser", left, Label::new(items).key("items"))
                    .icon(Icon::Folder)
                    .extent(Length::new(190.)?)
                    .expanded(!matches!(self, Self::Mixer)),
            )
            .window(
                ToolWindow::new("inspector", right, Label::new(details).key("details"))
                    .icon(Icon::Tune)
                    .edge(ToolEdge::Right)
                    .extent(Length::new(208.)?)
                    .expanded(matches!(self, Self::Mixer)),
            );
        let view = RegionLayout::new()
            .fixed()
            .top(Row::new(buttons).key("preview-tools"))
            .center(layout.key("local-tools"));
        Ok(Tab::new(id, title, view.key("preview")).fixed())
    }
}

impl Component for Workspace {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }
    fn update(&mut self, _: &mut UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(400., 280.)?)
    }
    fn arrange(&self, _: &mut ArrangeContext<'_>, _: Size) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let size = p.size();
        let (w, h) = (size.width(), size.height());
        let line = p.color(ColorRole::Outline);
        let blue = p.color(ColorRole::Primary);
        let ink = p.color(ColorRole::OnSurface);
        if w < 100. || h < 90. {
            return Ok(());
        }
        match self {
            Self::Notes => return graph(p, &["Notes", "Chord", "Arpeggiator", "Output"]),
            Self::Modulation => return graph(p, &["Beat phase", "LFO", "Scale", "Cutoff"]),
            Self::Samples => return wave(p, false),
            Self::Arrangement | Self::Patterns | Self::Mixer => {}
            Self::Analyze => return Ok(()),
        }
        if matches!(self, Self::Mixer) {
            let width = (w / 5.).min(118.);
            for (i, (name, gain)) in ["Pad", "Bass", "Lead", "Drums", "Master"]
                .into_iter()
                .zip([0.24, 0.42, 0.32, 0.5, 0.16])
                .enumerate()
            {
                let x = width * (i as f32 + 0.5);
                p.fill_line(Rect::new(x + width / 2. - 1., 0., 1., h)?, line);
                let label = p.text(name, None, pert_ui::TextStyle::Caption)?;
                label.paint(p, Point::new(x - label.size().width() / 2., 12.)?, ink)?;
                let length = h - 60.;
                p.fill_rect(Rect::new(x - 2., 40., 4., length)?, line);
                p.fill_rect(
                    Rect::new(x - 2., 40. + length * gain, 4., length * (1. - gain))?,
                    blue,
                );
                p.fill_rect(
                    Rect::new(x - width * 0.16, 40. + length * gain, width * 0.32, 10.)?,
                    ink,
                );
            }
            return Ok(());
        }
        let arrangement = matches!(self, Self::Arrangement);
        let rows: u8 = if arrangement { 6 } else { 24 };
        let row = h / f32::from(rows);
        let col = (w - 60.) / 16.;
        for i in 0..rows {
            let y = f32::from(i) * row;
            p.fill_line(Rect::new(0., y, w, 1.)?, line);
            let name = if arrangement {
                ["Pad", "Bass", "Lead", "Kick", "Snare", "Hat"][usize::from(i)]
            } else if i == 11 {
                "C4"
            } else if i == 23 {
                "C3"
            } else {
                ""
            };
            if !name.is_empty() && row > 14. {
                let t = p.text(name, None, pert_ui::TextStyle::Caption)?;
                t.paint(p, Point::new(8., y + (row - t.size().height()) / 2.)?, ink)?;
            }
        }
        for i in 0_u8..16 {
            let x = 60. + f32::from(i) * col;
            p.fill_line(
                Rect::new(x, 0., if i % 4 == 0 { 2. } else { 0.5 }, h)?,
                line,
            );
            if arrangement {
                for lane in 0_u8..6 {
                    if i % 4 == 0 && (i > 0 || lane == 0) && (lane != 2 || i >= 8) {
                        let color = if lane == 0 {
                            blue
                        } else {
                            p.color(ColorRole::Secondary)
                        };
                        p.fill_rect(
                            Rect::new(
                                x + 2.,
                                f32::from(lane) * row + 3.,
                                (col * 4. - 4.).max(0.),
                                row - 6.,
                            )?,
                            color,
                        );
                    }
                }
            } else {
                let y = f32::from([11_u8, 7, 4, 7, 9, 5, 2, 5][usize::from(i % 8)]) * row;
                p.fill_rect(Rect::new(x + 1., y + 1., col * 0.88, row - 2.)?, blue);
            }
        }
        Ok(())
    }
}

fn graph(p: &mut Painter, nodes: &[&str; 4]) -> Result<(), DrawError> {
    let size = p.size();
    let step = size.height() / 4.;
    let width = (size.width() * 0.72).min(210.);
    let x = (size.width() - width) / 2.;
    let accent = p.color(ColorRole::Primary);
    let ink = p.color(ColorRole::OnSurface);
    p.fill_line(
        Rect::new(size.width() / 2., step / 2., 2., step * 3.)?,
        accent,
    );
    for (i, name) in nodes.iter().enumerate() {
        let y = step * (i as f32 + 0.5);
        let height = (step * 0.68).min(46.);
        p.draw_shape(
            Rect::new(x, y - height / 2., width, height)?,
            Shape::rounded(Length::new(4.)?),
            ShapeStyle::fill(p.color(ColorRole::Surface)),
        )?;
        p.fill_rect(Rect::new(x, y - height / 2., 3., height)?, accent);
        let text = p.text(name, None, pert_ui::TextStyle::Caption)?;
        text.paint(
            p,
            Point::new(
                (size.width() - text.size().width()) / 2.,
                y - text.size().height() / 2.,
            )?,
            ink,
        )?;
    }
    Ok(())
}

struct Comparison {
    show: ReadSignal<bool>,
    enabled: bool,
}
impl Component for Comparison {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        self.enabled = cx.read(&self.show)?;
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(400., 280.)?)
    }
    fn arrange(&self, _: &mut ArrangeContext<'_>, _: Size) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        wave(p, self.enabled)
    }
}

// Illustrative curves only. No project samples or rendered audio are read.
fn wave(p: &mut Painter, compare: bool) -> Result<(), DrawError> {
    let (w, h) = (p.size().width(), p.size().height());
    if w < 80. || h < 60. {
        return Ok(());
    }
    let line = p.color(ColorRole::Outline);
    let ink = p.color(ColorRole::OnSurface);
    let label = p.text(
        if compare {
            "Example waveform    ·    B with reference A"
        } else {
            "Example waveform"
        },
        Some(w - 20.),
        pert_ui::TextStyle::Caption,
    )?;
    label.paint(p, Point::new(10., 6.)?, ink)?;
    let center = h / 2. + 12.;
    p.fill_line(Rect::new(0., center, w, 1.)?, line);
    for reference in [true, false] {
        if reference && !compare {
            continue;
        }
        let mut points = Vec::new();
        for index in 0..=512_u16 {
            let t = f32::from(index) / 512.;
            let phase = t * std::f32::consts::TAU * 12.;
            let signal = phase.sin()
                + if reference {
                    0.45 * (phase * 3.).sin()
                } else {
                    0.
                };
            let envelope = (12. * t).min(1.) * (1. - t);
            points.push(Point::new(
                w * t,
                center + signal * envelope * (h - 35.) * 0.32,
            )?);
        }
        let color = p.color(if reference {
            ColorRole::Secondary
        } else {
            ColorRole::Primary
        });
        p.stroke_polyline(&points, StrokeStyle::new(Length::new(1.5)?), color)?;
    }
    Ok(())
}
