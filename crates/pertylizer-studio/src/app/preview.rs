//! Navigable layout examples for trying local panels alongside the global keyboard.
use pert_ui::{
    Icon, RegionLayout, ToolEdge, ToolWindow, ToolWindowLayout, component::*, prelude::*,
};

use super::workspace::Editor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Workspace {
    Arrangement,
    Patterns,
    Mixer,
    Notes,
    Modulation,
    Samples,
    Analyze,
}

impl Workspace {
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

    pub(super) fn content(
        self,
        ui: &Runtime,
        session: &super::Session,
    ) -> Result<Element, RuntimeError> {
        let nav = &session.nav;
        let (heading, left, items, right, details, links): (_, _, _, _, _, &[Self]) = match self {
            Self::Arrangement => return super::arrangement::view(ui, session),
            Self::Patterns => return super::roll::view(ui, session),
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
            buttons
                .push(Link::new(name, nav.open(Editor::Preview(dest))).key(format!("open-{key}")));
        }
        let center = match self {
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
        let header = Row::new(buttons).key("preview-tools");
        let header = if let Some(strip) = nav.objects.strip(nav, self)? {
            Column::new([header, strip]).key("preview-header")
        } else {
            header
        };
        let view = RegionLayout::new()
            .fixed()
            .top(header)
            .center(layout.key("local-tools"));
        Ok(view.key("preview"))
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
            Self::Arrangement | Self::Patterns | Self::Analyze => return Ok(()),
            Self::Mixer => {}
        }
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
