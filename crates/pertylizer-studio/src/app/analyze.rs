//! Document-local observation. Only the analysis worker owns the telemetry reader.
mod capture;
mod detail;
mod display;
mod plots;
mod render;
pub(super) use render::Excerpt;
#[cfg(test)]
pub(super) mod tests;

use capture::Feed;
pub(super) use capture::{Clock, Replacement};
use pert_ui::{Capacity, Mailbox, SendError, UiSender, prelude::*};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{self, Receiver, SyncSender, TrySendError},
    },
    time::{Duration, Instant},
};
use synth_core_v2::DeviceSampleRate;
use synth_engine_v2::time::FrameCount;
use synth_engine_v2::{observe::Decimation, quantities::TapCount};
use synth_native_render::{
    analysis::*,
    owned_patch::jobs::{LiveObservationHub, ObservationTarget, audition::Audition},
    viz::*,
};

type Error = Box<dyn std::error::Error>;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
enum Channel {
    Left,
    Right,
    #[default]
    Mid,
    Side,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Position {
    Start,
    Middle,
    #[default]
    End,
}

#[derive(Default)]
struct Settings {
    range: Option<std::ops::Range<usize>>,
    pinned_range: Option<std::ops::Range<usize>>,
    frozen: Option<Arc<Clip>>,
    reference: Option<Arc<Clip>>,
    pinned: Position,
    pinned_channel: Channel,
    channel: Channel,
    delta: bool,
    position: Position,
}

#[derive(Clone, Debug, PartialEq)]
struct SourceId {
    target: ObservationTarget,
    key: Option<synth_core_v2::MidiNote>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Live,
    Release,
    Held,
    Interrupted,
    Limited,
    Silent,
    Render,
}
pub(super) struct Clip {
    loop_range: Option<(FrameCount, FrameCount)>,
    sample_revision: Option<synth_project_v2::authoring::revision::ProjectRevision>,
    sample: Option<crate::app::samples::AnalysisSource>,
    mono: bool,
    receipt: Option<render::Receipt>,
    label: String,
    rate: DeviceSampleRate,
    samples: Vec<[f32; 2]>,
    state: Phase,
    source: Option<SourceId>,
    missed: FrameCount,
    truncated: bool,
}

#[derive(Default)]
struct View {
    position: Position,
    channel: Channel,
    inspection: Option<detail::Selection>,
    reference: Option<Arc<Clip>>,
    clip: Option<Arc<Clip>>,
    status: String,
    scenes: Vec<VizScene>,
    details: String,
    has_reference: bool,
    targets: Vec<(ObservationTarget, String)>,
}

#[derive(Clone)]
struct Frame(Arc<View>);
impl PartialEq for Frame {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub(super) struct Editor {
    detail: detail::Inspector,
    opened: std::rc::Rc<std::cell::Cell<bool>>,
    enabled: Arc<AtomicBool>,
    frame: Signal<Frame>,
    actions: SyncSender<Action>,
    jobs: render::Jobs,
    pub(super) revision: Signal<Option<synth_project_v2::authoring::revision::ProjectRevision>>,
    message: Signal<String>,
    _updates: Mailbox<()>,
}

#[derive(Clone)]
pub(super) struct Input {
    pending: Arc<Mutex<Option<Result<Feed, String>>>>,
    enabled: Arc<AtomicBool>,
    thread: Arc<std::sync::OnceLock<std::thread::Thread>>,
}

enum Action {
    Inspect(Excerpt),
    Load(Arc<Clip>, Arc<AtomicBool>),
    Freeze(Option<Arc<Clip>>),
    Pin(Frame),
    Channel(Channel),
    Delta,
    Target(ObservationTarget),

    At(Position),
}

struct Worker {
    input: Input,
    actions: Receiver<Action>,
    updates: UiSender<()>,
    latest: Arc<Mutex<Option<Frame>>>,
    settings: Settings,
}

impl Editor {
    pub(super) fn new(ui: &Runtime) -> Result<(Self, Input), RuntimeError> {
        let frame = ui.signal(Frame(Arc::new(View {
            status: "Live · Play a key to inspect the instrument channel".into(),
            ..View::default()
        })));
        let (detail, mut request) = detail::Inspector::new(ui)?;
        let latest = Arc::new(Mutex::new(None));
        let out = frame.clone();
        let slot = latest.clone();
        let updates = ui.mailbox(Capacity::new(1)?, move |_, ()| {
            let pending = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
            if let Some(next) = pending {
                request(&next)?;
                out.set(next)?;
            }
            Ok(())
        })?;
        let (actions, rx) = mpsc::sync_channel(16);
        let input = Input {
            pending: Arc::default(),
            enabled: Arc::default(),
            thread: Arc::default(),
        };
        let message = ui.signal(String::new());
        let jobs = render::Jobs::new(ui, actions.clone(), message.clone())?;
        let worker = Worker {
            input: input.clone(),
            actions: rx,
            updates: updates.sender(),
            latest,
            settings: Settings::default(),
        };
        std::thread::Builder::new()
            .name("studio-analysis".into())
            .spawn(move || worker.run())
            .map_err(pert_ui::ApplicationError::new)?;
        Ok((
            Self {
                detail,
                opened: Default::default(),
                enabled: input.enabled.clone(),
                frame,
                actions,
                jobs,
                revision: ui.signal(None),
                message,
                _updates: updates,
            },
            input,
        ))
    }
}

impl Worker {
    fn publish(&self, view: View) {
        self.latest
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .replace(Frame(Arc::new(view)));
        match self.updates.send(()) {
            Ok(()) | Err(SendError::Full(())) => {} // A queued wake reads the newest frame.
            Err(SendError::Closed(())) => {}        // Document closed.
        }
    }

    fn run(mut self) {
        self.input.thread.get_or_init(std::thread::current);
        let mut active: Option<Feed> = None;
        let mut live = None;
        let mut status = String::from("Waiting for audio");
        let mut last = Instant::now();
        let mut dirty = false;
        while !self.updates.is_closed() {
            let pending = self
                .input
                .pending
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
            if let Some(next) = pending {
                live = None;
                if self.settings.frozen.is_none() {
                    self.settings.position = Position::End;
                }
                active = match next {
                    Ok(feed) => {
                        status = format!("Waiting · {}", feed.label);
                        Some(feed)
                    }
                    Err(reason) => {
                        status = reason;
                        None
                    }
                };
                dirty = true;
            }
            if let Some(feed) = &mut active {
                match feed.reconcile() {
                    Ok(true) => {
                        live = None;
                        dirty = true;
                        status = feed
                            .lost
                            .clone()
                            .unwrap_or_else(|| format!("Resuming · {}", feed.label));
                    }
                    Ok(false) => {}
                    Err(e) => {
                        active = None;
                        live = None;
                        dirty = true;
                        status = e.to_string();
                    }
                }
            }
            if let Some(feed) = &mut active {
                let ended = feed.poll();
                if ended || last.elapsed() >= Duration::from_millis(33) {
                    live = feed.clip(ended);
                    if ended && live.is_none() {
                        status = format!("No signal · {}", feed.label);
                    }
                    last = Instant::now();
                    dirty |= self.settings.frozen.is_none();
                    if ended {
                        active = None;
                    }
                }
            }
            while let Ok(action) = self.actions.try_recv() {
                match action {
                    Action::Inspect(excerpt) => {
                        self.settings.range = Some(excerpt.bounds);
                        self.settings.frozen = Some(excerpt.clip);
                        self.settings.position = Position::Start;
                    }
                    Action::Load(clip, token) => {
                        if token.load(Ordering::Acquire) {
                            continue;
                        }
                        self.settings.frozen = Some(clip);
                        self.settings.range = None;
                        self.settings.position = Position::Start;
                    }
                    Action::Freeze(clip) => {
                        if !self
                            .settings
                            .frozen
                            .as_ref()
                            .zip(clip.as_ref())
                            .is_some_and(|(a, b)| Arc::ptr_eq(a, b))
                        {
                            self.settings.range = None;
                        }
                        self.settings.frozen = clip;
                        if self.settings.frozen.is_none() {
                            self.settings.position = Position::End;
                        }
                    }
                    Action::Pin(frame) => {
                        self.settings.reference = frame.0.clip.clone();
                        self.settings.pinned_range =
                            frame.0.inspection.as_ref().map(|s| s.bounds.clone());
                        self.settings.pinned = frame.0.position;
                        self.settings.pinned_channel = frame.0.channel;
                    }
                    Action::Target(target) => {
                        self.settings.frozen = None;
                        self.settings.range = None;
                        self.settings.position = Position::End;
                        if let Some(feed) = &mut active {
                            live = None;
                            status = match feed.select(target) {
                                Ok(()) => format!("Waiting · {}", feed.label),
                                Err(e) => format!("Source unavailable · {e}"),
                            };
                        }
                    }
                    Action::Channel(c) => self.settings.channel = c,
                    Action::Delta => self.settings.delta = !self.settings.delta,
                    Action::At(at) => self.settings.position = at,
                }
                dirty = true;
            }
            if dirty {
                let clip = self.settings.frozen.clone().or_else(|| live.clone());
                let mut view = match clip {
                    Some(c) => plots::build(c, &self.settings).unwrap_or_else(|e| View {
                        status: e.to_string(),
                        ..View::default()
                    }),
                    None => View {
                        status: status.clone(),
                        ..View::default()
                    },
                };
                if let Some(feed) = &active {
                    view.targets = feed.targets();
                }
                view.reference = self.settings.reference.clone();
                self.publish(view);
                dirty = false;
            }
            std::thread::park_timeout(Duration::from_millis(if active.is_some() { 3 } else { 30 }));
        }
    }
}
