use super::*;
use pert_ui::{RegionLayout, ToolWindow, ToolWindowLayout, component::*};
struct Graph {
    frame: ReadSignal<Frame>,
    current: Frame,
    compare: ReadSignal<bool>,
    show: bool,
    single: Option<usize>,
    enabled: Arc<AtomicBool>,
    opened: std::rc::Rc<std::cell::Cell<bool>>,
}

impl Editor {
    pub(in crate::app) fn readings(&self) -> Result<ReadSignal<String>, RuntimeError> {
        self.frame.read_only().map(|f| f.0.details.clone())
    }
    pub(in crate::app) fn meter(&self) -> Result<ReadSignal<String>, RuntimeError> {
        self.frame.read_only().map(|f| {
            if f.0.clip.is_some() {
                format!("{} · {}", f.0.status, f.0.details)
            } else {
                String::new()
            }
        })
    }
    fn button(
        &self,
        key: &str,
        label: &str,
        action: impl Fn(&Frame) -> Action + 'static,
    ) -> Element {
        self.action_button(key, label, action).key(key.to_owned())
    }
    fn action_button(
        &self,
        key: &str,
        label: &str,
        action: impl Fn(&Frame) -> Action + 'static,
    ) -> Button {
        let cancellation = self.jobs.cancellation.clone();
        let key_is_freeze = key == "freeze";
        let enabled = self.enabled.clone();
        let tx = self.actions.clone();
        let signal = self.frame.clone();
        let message = self.message.clone();
        Button::new(label.to_owned(), move |_: &mut EventContext| {
            let current = signal.get()?;
            let request = action(&current);
            if matches!(request, Action::Delta) && !current.0.has_reference {
                return message.set("Pin a compatible A first".into());
            }
            if key_is_freeze && current.0.clip.is_none() {
                return message.set("Play a note first".into());
            }
            if matches!(request, Action::Pin(_)) && current.0.clip.is_none() {
                return message.set("Play a note first".into());
            }
            if matches!(request, Action::Freeze(_)) {
                cancellation.cancel();
            }
            if matches!(request, Action::Freeze(None)) {
                enabled.store(true, Ordering::Release);
            }
            message.set(match tx.try_send(request) {
                Ok(()) => String::new(),
                Err(TrySendError::Full(_)) => "Analysis busy".into(),
                Err(TrySendError::Disconnected(_)) => "Analysis unavailable".into(),
            })
        })
    }
    fn tap_list(&self, frame: &ReadSignal<Frame>, probes: bool) -> Result<Element, RuntimeError> {
        let pick = self.picker();
        let notice = self.message.clone();
        let list = Dynamic::new(frame.map(|f| f.0.targets.clone())?, move |_, targets| {
            let mut rows = Vec::new();
            for (target, name) in targets.iter().filter(|(t, _)| is_probe(t) == probes) {
                let target = target.clone();
                let key = format!("tap-{target:?}");
                let notice = notice.clone();
                let pick = pick.clone();
                rows.push(
                    Button::new(name.clone(), move |_| {
                        notice.set(if pick(target.clone())? {
                            String::new()
                        } else {
                            "Cannot switch source".into()
                        })
                    })
                    .key(key),
                );
            }
            if rows.is_empty() {
                rows.push(
                    Label::new(if probes {
                        "Play a key or start transport"
                    } else {
                        "Start playback"
                    })
                    .key("idle"),
                );
            }
            Column::new(rows).gap(4).key("destinations")
        });
        Ok(list.key(if probes {
            "patch-targets"
        } else {
            "mix-targets"
        }))
    }
    pub(in crate::app) fn view(
        &self,
        ui: &Runtime,
        session: &crate::app::Session,
    ) -> Result<Element, RuntimeError> {
        use crate::app::{preview::Workspace, workspace::Editor as Destination};
        let nav = &session.nav;
        let icons = &nav.icons;
        let compare = ui.signal(true);
        let frame = self.frame.read_only();
        let initial = frame.get()?;
        let graph = |key: &str, single| {
            Element::new(
                key.to_owned(),
                Graph {
                    frame: frame.clone(),
                    current: initial.clone(),
                    single,
                    compare: compare.read_only(),
                    show: true,
                    enabled: self.enabled.clone(),
                    opened: self.opened.clone(),
                },
            )
        };
        let tools = Row::new([
            self.button("resume-live", "Live", |_| Action::Freeze(None)),
            self.button("freeze", "Freeze", |f| Action::Freeze(f.0.clip.clone())),
            self.action_button("pin-a", "Pin A", |f| Action::Pin(f.clone()))
                .leading_icon(icons.audio_capture.clone())
                .key("pin-a"),
            pert_ui::InlineToggle::new(compare.clone(), "Compare with A")
                .glyph("A")
                .key("compare"),
            self.button("difference", "B − A", |_| Action::Delta),
        ])
        .key("analyze-actions");
        let enabled = self.enabled.clone();
        let notice = self.message.clone();
        let samples = std::rc::Rc::downgrade(&session.samples);
        let selected = self.frame.clone();
        let mut open = nav.open(Destination::Preview(Workspace::Samples));
        let sources = Column::new([
            Button::new("Disarm", move |_| {
                enabled.store(false, Ordering::Release);
                notice.set("New captures off · Live to resume".into())
            })
            .key("disarm"),
            Link::new("Samples", move |cx| {
                if let Some(source) = selected.get()?.0.clip.as_ref().and_then(|c| c.sample)
                    && let Some(editor) = samples.upgrade()
                {
                    editor.reveal(cx, source)?;
                }
                open(cx)
            })
            .key("open-samples"),
            Link::new("Mixer", nav.open(Destination::Preview(Workspace::Mixer))).key("open-mixer"),
            Label::new("Fixed voice slots and monitors").key("probe-label"),
            self.tap_list(&frame, true)?,
            self.button("left", "Left", |_| Action::Channel(Channel::Left)),
            self.button("right", "Right", |_| Action::Channel(Channel::Right)),
            self.button("mid", "Mid", |_| Action::Channel(Channel::Mid)),
            self.button("side", "Side", |_| Action::Channel(Channel::Side)),
            self.button("attack", "Start", |_| Action::At(Position::Start)),
            self.button("middle", "Middle", |_| Action::At(Position::Middle)),
            self.button("end", "End", |_| Action::At(Position::End)),
        ])
        .key("sources");
        let buses = self.tap_list(&frame, false)?;
        let signal = ReadSignal::combine((&frame, &self.revision), |(f, revision)| {
            if f.0
                .clip
                .as_ref()
                .and_then(|c| c.receipt.map(|r| r.revision).or(c.sample_revision))
                .is_some_and(|r| revision.is_some_and(|rev| r != rev))
            {
                format!("Different revision · {}", f.0.status)
            } else {
                f.0.status.clone()
            }
        })?;
        let monitor = |key: &str, single| {
            RegionLayout::new()
                .fixed()
                .top(Label::new(signal.clone()).key("source"))
                .center(graph(key, single))
                .key(format!("{key}-panel"))
        };
        let layout = ToolWindowLayout::new(self.detail.tabs(graph("comparison", None), icons))
            .detachable(true)
            .window(
                ToolWindow::new("render-settings", "Render", self.render_panel(ui, session)?)
                    .icon(icons.render_note.clone())
                    .extent(Length::new(220.)?)
                    .edge(pert_ui::ToolEdge::Right),
            )
            .window(
                ToolWindow::new(
                    "browser",
                    "Sources",
                    pert_ui::ScrollArea::new(sources).key("source-scroll"),
                )
                .icon(icons.signal_source.clone())
                .extent(Length::new(275.)?)
                .expanded(true),
            )
            .window(
                ToolWindow::new(
                    "buses",
                    "Mixer taps",
                    pert_ui::ScrollArea::new(buses).key("tap-scroll"),
                )
                .icon(icons.mixer_tap.clone())
                .extent(Length::new(270.)?),
            )
            .window(
                ToolWindow::new("scope-tool", "Scope", monitor("scope-graph", Some(0)))
                    .icon(icons.module("oscilloscope"))
                    .edge(pert_ui::ToolEdge::Right)
                    .extent(Length::new(350.)?),
            )
            .window(
                ToolWindow::new(
                    "spectrum-tool",
                    "Spectrum",
                    monitor("spectrum-graph", Some(1)),
                )
                .icon(icons.module("spectrum_analyzer"))
                .edge(pert_ui::ToolEdge::Right)
                .extent(Length::new(350.)?),
            )
            .window(
                ToolWindow::new(
                    "levels-tool",
                    "Levels",
                    Column::new([
                        Label::new(signal.clone()).key("source"),
                        Label::new(self.readings()?).key("levels"),
                    ])
                    .key("readout"),
                )
                .icon(icons.module("level_meter"))
                .edge(pert_ui::ToolEdge::Right),
            );
        Ok(RegionLayout::new()
            .fixed()
            .top(
                Column::new([tools, Label::new(signal.clone()).key("signal")])
                    .key("analysis-header"),
            )
            .center(layout.key("local-tools"))
            .bottom(
                Column::new([
                    Label::new(frame.map(|f| f.0.details.clone())?).key("readings"),
                    Label::new(self.message.read_only()).key("notice"),
                ])
                .key("analysis-footer"),
            )
            .key("preview"))
    }
}
impl Component for Graph {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        self.current = cx.read(&self.frame)?;
        self.show = cx.read(&self.compare)?;
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(500., 360.)?)
    }
    fn arrange(&self, _: &mut ArrangeContext<'_>, _: Size) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        if !self.opened.replace(true) {
            self.enabled.store(true, Ordering::Release);
        }
        let scenes = &self.current.0.scenes;
        if scenes.is_empty() {
            return Ok(());
        }
        if let Some(index) = self.single
            && let Some(s) = scenes.get(index)
        {
            return paint_scene(p, s, 0., p.size().height(), self.show);
        }
        let height = p.size().height() / scenes.len() as f32;
        for (i, s) in scenes.iter().enumerate() {
            paint_scene(p, s, i as f32 * height, height, self.show)?;
        }
        Ok(())
    }
}

pub(super) fn paint_scene(
    p: &mut Painter,
    scene: &VizScene,
    top: f32,
    height: f32,
    show: bool,
) -> Result<(), DrawError> {
    use ColorRole::{OnSurface, Outline, Primary, Secondary};
    let w = p.size().width() - 16.;
    let h = height - 48.;
    if w < 80. || h < 32. {
        return Ok(());
    }
    let point = |v: VizPoint| {
        Point::new(
            8. + w * v.x.clamp(0., 1.),
            top + 26. + h * v.y.clamp(0., 1.),
        )
    };
    if !show && scene.title == "Spectrum A/B Delta" {
        return p
            .text(
                "Enable Compare with A or exit B − A",
                Some(w),
                pert_ui::TextStyle::Caption,
            )?
            .paint(p, Point::new(8., top + 2.)?, p.color(OnSurface));
    }
    p.text(&scene.title, Some(w), pert_ui::TextStyle::Caption)?
        .paint(p, Point::new(8., top + 2.)?, p.color(OnSurface))?;
    let mut last_y = f32::NEG_INFINITY;
    for item in &scene.primitives {
        match item {
            VizPrimitive::RangeBand {
                horizontal: false,
                start,
                end,
                ..
            } => {
                for x in [start, end] {
                    p.fill_line(Rect::new(8. + x * w, top + 26., 2., h)?, p.color(Secondary));
                }
            }
            VizPrimitive::Heatmap2D {
                width,
                height,
                values,
                ..
            } if *width > 0 && *height > 0 => {
                let dx = w / *width as f32;
                let dy = h / *height as f32;
                for (i, &v) in values.iter().enumerate() {
                    if v < 0.03 {
                        continue;
                    }
                    let color = pert_ui::Color::from_srgb8(
                        (255. * v * v) as u8,
                        (245. * v) as u8,
                        (225. * (1. - (v * 1.6 - 1.).abs())) as u8,
                        255,
                    );
                    p.fill_rect(
                        Rect::new(
                            8. + dx * (i % width) as f32,
                            top + 26. + dy * (i / width) as f32,
                            dx + 0.25,
                            dy + 0.25,
                        )?,
                        color,
                    );
                }
            }
            VizPrimitive::ScatterCloud { points, .. } => {
                for v in points {
                    let pos = point(VizPoint::new(v.x, v.y))?;
                    p.fill_rect(Rect::new(pos.x(), pos.y(), 1.8, 1.8)?, p.color(Primary));
                }
            }
            VizPrimitive::MeterBar {
                rect,
                vertical: true,
                fill_norm,
                rms_norm,
                peak_hold_norm,
                clipped,
                ..
            } => {
                let x = 8. + rect.x * w;
                let y = top + 26. + (rect.y + rect.height) * h;
                let span = rect.height * h;
                let height = span * fill_norm;
                p.fill_rect(
                    Rect::new(x, y - height, rect.width * w, height)?,
                    p.color(if *clipped { ColorRole::Error } else { Primary }),
                );
                for norm in [rms_norm, peak_hold_norm].into_iter().flatten() {
                    p.fill_line(
                        Rect::new(x, y - span * norm, rect.width * w, 2.)?,
                        p.color(OnSurface),
                    );
                }
            }
            VizPrimitive::MarkerLine {
                horizontal: false,
                pos,
                ..
            } => {
                p.fill_line(
                    Rect::new(8. + pos * w, top + 26., 1., h)?,
                    p.color(Secondary),
                );
            }
            VizPrimitive::GridLine {
                start,
                end,
                role: VizRole::GridMajor,
            } => {
                let a = point(*start)?;
                let b = point(*end)?;
                p.fill_line(
                    Rect::new(
                        a.x().min(b.x()),
                        a.y().min(b.y()),
                        (a.x() - b.x()).abs().max(1.),
                        (a.y() - b.y()).abs().max(1.),
                    )?,
                    p.color(Outline),
                );
            }
            VizPrimitive::MarkerLine {
                horizontal: true,
                pos,
                label,
                ..
            } => {
                let y = top + 26. + h * pos;
                p.fill_line(Rect::new(8., y, w, 1.)?, p.color(OnSurface));
                if let Some(text) = label {
                    p.text(text, Some(56.), pert_ui::TextStyle::Caption)?
                        .paint(p, Point::new(w - 48., y - 16.)?, p.color(OnSurface))?;
                }
            }
            VizPrimitive::Label { at, text, .. } if at.x <= 0.02 => {
                let y = point(*at)?.y();
                if (y - last_y).abs() >= 16. {
                    last_y = y;
                    p.text(text, Some(60.), pert_ui::TextStyle::Caption)?
                        .paint(p, Point::new(8., y - 8.)?, p.color(OnSurface))?;
                }
            }
            VizPrimitive::Label { at, text, .. } if at.y > 0.96 && at.x > 0.02 => {
                let x = (point(*at)?.x() - 14.).clamp(0., w - 32.);
                p.text(text, Some(46.), pert_ui::TextStyle::Caption)?
                    .paint(p, Point::new(x, top + height - 21.)?, p.color(OnSurface))?;
            }
            VizPrimitive::Polyline {
                points,
                role,
                stroke_width,
            } if points.len() > 1 => {
                if !show && *role == VizRole::ReferenceTrace {
                    continue;
                }
                let color = p.color(
                    if matches!(
                        role,
                        VizRole::ReferenceTrace | VizRole::SecondaryTrace | VizRole::PeakHold
                    ) {
                        Secondary
                    } else {
                        Primary
                    },
                );
                let pts = points
                    .iter()
                    .copied()
                    .map(point)
                    .collect::<Result<Vec<_>, _>>()?;
                p.stroke_polyline(&pts, StrokeStyle::new(Length::new(*stroke_width)?), color)?;
            }
            VizPrimitive::MinMaxBand {
                xs,
                y_top,
                y_bottom,
                role,
            } => {
                for ((&x, &a), &b) in xs.iter().zip(y_top).zip(y_bottom) {
                    let pos = point(VizPoint::new(x, a))?;
                    p.fill_line(
                        Rect::new(
                            pos.x(),
                            pos.y(),
                            1.,
                            ((b.clamp(0., 1.) - a.clamp(0., 1.)) * h).max(1.),
                        )?,
                        p.color(if *role == VizRole::SecondaryTrace {
                            Secondary
                        } else {
                            Primary
                        }),
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}
