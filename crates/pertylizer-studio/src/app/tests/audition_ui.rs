mod interval_grid;
mod mixer;
mod music;
mod note_labs;
mod settings;
use super::*;
use crate::{document::app_error, song::Song};
use std::time::{Duration, Instant};

struct Lab {
    ui: Runtime,
    session: Rc<Session>,
    root: WidgetId,
    commands: commands::Commands,
}
impl Lab {
    fn open(connected: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let mut song = Song::connection_lab().map_err(app_error)?;
        if connected {
            let cable = song.case.take().ok_or("cable")?.cable;
            song.connect(cable).map_err(app_error)?;
        }
        Self::mount(song)
    }

    fn mount(song: Song) -> Result<Self, Box<dyn std::error::Error>> {
        Self::mount_at(song, None)
    }

    fn mount_at(song: Song, path: Option<PathBuf>) -> Result<Self, Box<dyn std::error::Error>> {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1280., 820., 1.)?)?;
        let commands = commands::Commands::new(&mut ui)?;
        let root = mount_with_commands(
            &mut ui,
            Rc::new(std::cell::RefCell::new(song)),
            path,
            None,
            "test".into(),
            commands.clone(),
            None,
        )?;
        Driver::new(&mut ui).settle()?;
        let session = commands.session()?;
        Ok(Self {
            ui,
            session,
            root,
            commands,
        })
    }
    fn click(&mut self, key: &str) -> TestResult {
        let button = self.ui.find_descendant(&self.root, key)?.ok_or("control")?;
        Driver::new(&mut self.ui).click(&button)?;
        Driver::new(&mut self.ui).settle()?;
        Ok(())
    }
    fn press(&mut self) -> TestResult {
        let keys = self
            .ui
            .find_descendant(&self.root, "piano-keys")?
            .ok_or("keyboard")?;
        let r = self.ui.bounds(&keys)?.ok_or("bounds")?;
        let keyboard = ui_pilot::inspect(&self.ui, &keys)?;
        let Some(pert_ui::InspectValue::List(notes)) =
            keyboard.details.properties.get("white_keys_midi")
        else {
            return Err("Missing keyboard notes".into());
        };
        let index = notes
            .iter()
            .position(|note| *note == pert_ui::InspectValue::Number(69.))
            .ok_or("A4 is off screen")?;
        let fraction =
            (f32::from(u16::try_from(index)?) + 0.5) / f32::from(u16::try_from(notes.len())?);
        let point = Point::new(r.x() + fraction * r.width(), r.y() + r.height() * 0.8)?;
        pointer(
            &mut self.ui,
            point,
            PointerKind::Press(PointerButton::Primary),
        )?;
        assert_eq!(self.session.audition.held().ok_or("held")?.1.as_u8(), 69);
        Ok(())
    }
    fn up(&mut self) -> TestResult {
        pointer(
            &mut self.ui,
            Point::new(20., 20.)?,
            PointerKind::Release(PointerButton::Primary),
        )
    }
    fn wait(&mut self, text: &str) -> TestResult {
        self.wait_for(text, |_, status| status.contains(text))
    }
    fn wait_for(&mut self, text: &str, ready: impl Fn(&Session, &str) -> bool) -> TestResult {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            Driver::new(&mut self.ui).settle()?;
            let status = self.session.audition.status().get()?;
            if ready(&self.session, &status) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!("waiting for {text}, got {status}").into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    fn latch(&mut self) -> TestResult {
        self.click("keyboard-hold")?;
        self.press()?;
        self.up()?;
        self.wait("Rendering")?;
        assert!(self.session.audition.held().is_some());
        Ok(())
    }
    fn stopped(&self) -> TestResult {
        assert_eq!(self.session.audition.held(), None);
        assert!(!self.session.audition.hold().get()?);
        Ok(())
    }
}

#[test]
fn audio_toggle_preserves_idle_hold_and_stops_an_active_gesture() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.click("keyboard-hold")?;
    for expected in [true, false] {
        lab.click("audio-status")?;
        assert_eq!(lab.session.audition.audio().get()?, expected);
        assert!(lab.session.audition.hold().get()?);
    }
    lab.press()?;
    lab.up()?;
    lab.wait("Rendering")?;
    lab.click("audio-status")?;
    lab.stopped()?;
    lab.wait("stopped")
}

#[test]
fn audio_toggle_stops_the_tail_without_disarming_the_next_hold() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    lab.click("keyboard-hold")?;
    lab.wait("Released")?;
    lab.click("keyboard-hold")?;
    lab.click("audio-status")?;
    lab.wait("stopped")?;
    assert!(lab.session.audition.hold().get()?);
    lab.click("audition-panic")?;
    lab.stopped()
}

#[test]
fn hold_releases_on_toggle_and_panic() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    lab.click("keyboard-hold")?;
    lab.wait("Released")?;
    lab.stopped()?;
    lab.latch()?;
    lab.click("audition-panic")?;
    lab.stopped()?;
    lab.wait("stopped")?;
    Ok(())
}

#[test]
fn release_outside_and_capture_loss_reach_the_preview() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.press()?;
    lab.wait("Rendering")?;
    lab.up()?;
    lab.wait("Released")?;
    lab.stopped()?;
    lab.press()?;
    lab.wait("Rendering")?;
    lab.ui.cancel_input()?;
    lab.wait("stopped")?;
    lab.stopped()
}

#[test]
fn hide_detach_and_redock_cancel_a_latch() -> TestResult {
    detached_latch(false)
}

#[test]
fn closing_detached_keyboard_cancels_a_latch() -> TestResult {
    detached_latch(true)
}

fn detached_latch(close: bool) -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    global_tools::click(&mut lab.ui, &lab.root, "Keyboard")?;
    lab.stopped()?;
    global_tools::click(&mut lab.ui, &lab.root, "Keyboard")?;
    lab.latch()?;
    lab.click("detach-keyboard")?;
    lab.stopped()?;
    use pert_ui::{PresentationAction, PresentationStatus};
    let mut window = None;
    for request in lab.ui.take_presentation_requests()? {
        if let PresentationAction::Detach { view, options } = request.action() {
            let prepared = lab.ui.prepare_detach(view, options.clone())?;
            let detached = lab.ui.commit_detach(prepared)?;
            request.complete(PresentationStatus::Presented(detached.clone()))?;
            window = Some(detached);
        }
    }
    let window = window.ok_or("no detached keyboard")?;
    lab.ui.select_window(&window)?;
    Driver::new(&mut lab.ui).settle()?;
    lab.latch()?;
    if close {
        assert!(matches!(
            lab.ui.close_detached_window()?,
            PresentationStatus::Closed
        ));
    } else {
        lab.ui.redock(&window)?;
    }
    Driver::new(&mut lab.ui).settle()?;
    lab.stopped()
}

fn replace_document(lab: &mut Lab) -> TestResult {
    let close = lab
        .session
        .owner
        .borrow()
        .core
        .close_intent()
        .map_err(app_error)?;
    let next = Song::connection_lab().map_err(app_error)?;
    mount_with_commands(
        &mut lab.ui,
        Rc::new(std::cell::RefCell::new(next)),
        None,
        None,
        "replacement".into(),
        lab.commands.clone(),
        Some((&lab.root, close)),
    )?;
    Driver::new(&mut lab.ui).settle()?;
    Ok(())
}

#[test]
fn document_change_and_replacement_retire_the_voice() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    // Quantum-rate envelope release now updates live without retiring the held voice.
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(
            revision.expected(),
            synth_project_v2::identity::NodeId::try_from(44)?,
            "/release",
            "0.1",
        )
        .map_err(app_error)?;
    }
    lab.wait("release 0.1 applied")?;
    assert!(lab.session.audition.held().is_some());
    // Structural edits (like changing oscillator waveform) still retire the voice.
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(
            revision.expected(),
            synth_project_v2::identity::NodeId::try_from(42)?,
            "/waveform",
            "\"Square\"",
        )
        .map_err(app_error)?;
    }
    lab.stopped()?;
    lab.wait("Project changed")?;
    lab.latch()?;
    replace_document(&mut lab)?;
    lab.stopped()?;
    lab.wait("stopped")?;
    assert!(lab.commands.session()?.audition.held().is_none());
    assert!(lab.commands.session()?.audition.status().get()?.is_empty());
    Ok(())
}

#[test]
fn refused_patch_reports_the_missing_connection() -> TestResult {
    let mut lab = Lab::open(false)?;
    lab.click("keyboard-hold")?;
    lab.press()?;
    lab.up()?;
    lab.wait("Connect the oscillator")?;
    lab.stopped()
}

#[test]
fn removing_keys_without_a_mode_change_resets_the_footer() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let keys = lab
        .ui
        .find_descendant(&lab.root, "piano-keys")?
        .ok_or("keys")?;
    lab.ui.unmount(&keys)?;
    lab.wait("stopped")?;
    lab.stopped()
}

#[test]
fn switching_instruments_during_release_retires_the_old_plan() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.press()?;
    lab.wait("Rendering")?;
    lab.up()?;
    lab.wait("Released")?;
    let missing = synth_project_v2::identity::InstrumentId::try_from(24)?;
    assert!(
        lab.session
            .audition
            .press(missing, synth_core_v2::MidiNote::new(69)?)?
    );
    lab.session.audition.pointer_up()?;
    lab.wait("Cannot preview")?;
    lab.latch()?;
    lab.click("audition-panic")?;
    lab.stopped()
}

#[test]
fn new_press_consumes_cancel_before_the_mailbox_wakes() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let controller = &lab.session.audition;
    let (id, note) = controller.held().ok_or("latch")?;
    controller.cancel_input();
    assert!(controller.press(id, note)?);
    assert!(!controller.hold().get()?);
    controller.pointer_up()?;
    lab.wait("Released")?;
    lab.stopped()
}

impl Lab {
    fn cutoff(&self, value: &str) -> TestResult {
        let mut song = self.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(
            revision.expected(),
            synth_project_v2::identity::NodeId::try_from(43)?,
            "/cutoff",
            value,
        )
        .map_err(app_error)?;
        Ok(())
    }
}

#[test]
fn held_cutoff_follows_mcp_undo_and_redo() -> TestResult {
    use synth_project_v2::authoring::operations::HistoryDirection;
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let held = lab.session.audition.held();
    crate::mcp::write_for_test(
        lab.session.owner.clone(),
        synth_project_v2::identity::NodeId::try_from(43)?,
        "/cutoff",
        "821.0",
    )
    .map_err(app_error)?;
    lab.wait("Cutoff 821 Hz applied")?;
    for (direction, expected) in [
        (HistoryDirection::Undo, "1200"),
        (HistoryDirection::Redo, "821"),
    ] {
        {
            let mut song = lab.session.owner.borrow_mut();
            let revision = song.core.snapshot().revision();
            song.core
                .change_history(revision.expected(), direction)
                .map_err(app_error)?;
        }
        lab.wait(&format!("Cutoff {expected} Hz applied"))?;
        assert_eq!(lab.session.audition.held(), held);
        assert!(lab.session.audition.hold().get()?);
    }
    lab.click("keyboard-hold")?;
    lab.wait("Released")
}

impl Lab {
    fn drag_cutoff(&mut self, offset: f32) -> Result<Point, Box<dyn std::error::Error>> {
        let card = self
            .ui
            .find_descendant(&self.root, "node-43")?
            .ok_or("filter")?;
        let knob = within(&self.ui, &card, "cutoff", "knob")?.ok_or("knob")?;
        let r = self.ui.bounds(&knob)?.ok_or("bounds")?;
        let start = r.center();
        let end = start.offset(0., offset)?;
        pointer(
            &mut self.ui,
            start,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(&mut self.ui, end, PointerKind::Move)?;
        self.wait("Hz preview")?;
        Ok(end)
    }

    fn revision(&self) -> synth_project_v2::authoring::revision::ProjectRevision {
        self.session.owner.borrow().core.snapshot().revision()
    }
}

#[test]
fn cutoff_drag_reports_an_inaudible_value_and_recovers() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let before = lab.revision();
    let end = lab.drag_cutoff(-16.)?;
    // The dial tops out at 20 kHz. Simulate a 32 kHz output at the UI boundary.
    lab.session
        .audition
        .simulate_preview_rate(synth_core_v2::DeviceSampleRate::new(32_000)?);
    pointer(&mut lab.ui, end.offset(0., -800.)?, PointerKind::Move)?;
    lab.wait("At or above Nyquist")?;
    pointer(&mut lab.ui, end, PointerKind::Move)?;
    assert!(!lab.session.audition.status().get()?.contains("Nyquist"));
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    lab.wait("Cutoff 1200 Hz restored")?;
    assert_eq!(lab.revision(), before);
    Ok(())
}

#[test]
fn cutoff_drag_preview_escapes_without_a_document_change() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let before = lab.revision();
    let held = lab.session.audition.held();
    let end = lab.drag_cutoff(-16.)?;
    assert_eq!(lab.revision(), before);
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    lab.wait("Cutoff 1200 Hz restored")?;
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(lab.revision(), before);
    assert_eq!(lab.session.audition.held(), held);
    Ok(())
}

#[test]
fn cutoff_drag_preview_cannot_overwrite_a_newer_commit() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let end = lab.drag_cutoff(-16.)?;
    lab.cutoff("735")?;
    lab.wait("Cutoff 735 Hz applied")?;
    let committed = lab.revision();
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    // Delivery is asynchronous. A stale restore must neither have arrived
    // nor be waiting in the worker when we check the displayed value.
    assert!(!lab.session.audition.awaiting_cutoff());
    assert_eq!(lab.revision(), committed);
    assert!(
        lab.session
            .audition
            .status()
            .get()?
            .contains("Cutoff 735 Hz applied")
    );
    Ok(())
}

#[test]
fn cutoff_drag_preview_survives_neither_focus_loss_nor_panic() -> TestResult {
    for panic in [false, true] {
        let mut lab = Lab::open(true)?;
        lab.latch()?;
        let initial = lab.revision();
        lab.drag_cutoff(-18.)?;
        if panic {
            lab.session.audition.stop()?;
            lab.ui.cancel_input()?;
            lab.wait("stopped")?;
            lab.stopped()?;
        } else {
            lab.ui.cancel_input()?;
            lab.wait("Cutoff 1200 Hz restored")?;
        }
        assert_eq!(lab.revision(), initial);
    }
    Ok(())
}

#[test]
fn cutoff_drag_preview_continues_across_an_unrelated_filter_edit() -> TestResult {
    // Change another filter without resynchronizing the dragged parameter.
    let project = crate::audition_tests::two_filters().map_err(app_error)?;
    let mut lab = Lab::mount(Song::of(serde_json::from_value(project)?).map_err(app_error)?)?;
    lab.latch()?;
    let end = lab.drag_cutoff(20.)?;
    let before = lab.revision();
    lab.session
        .owner
        .borrow_mut()
        .write_field_json(
            before.expected(),
            synth_project_v2::identity::NodeId::try_from(55)?,
            "/cutoff",
            "850",
        )
        .map_err(app_error)?;
    lab.wait("Cutoff 850 Hz applied")?;
    let latest = lab.revision();
    let end = end.offset(0., 5.)?;
    pointer(&mut lab.ui, end, PointerKind::Move)?;
    lab.wait("Hz preview")?;
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    lab.wait("Hz applied · Filter 43")?;
    assert_eq!(
        lab.revision().ordinal().as_u64(),
        latest.ordinal().as_u64() + 1
    );
    assert!(lab.session.audition.held().is_some());
    Ok(())
}

#[test]
fn cutoff_drag_preview_rejection_restores_the_original_filter() -> TestResult {
    let project = crate::audition_tests::two_filters().map_err(app_error)?;
    let mut lab = Lab::mount(Song::of(serde_json::from_value(project)?).map_err(app_error)?)?;
    lab.latch()?;
    let end = lab.drag_cutoff(20.)?;
    let before = lab.revision();
    // Race a write against a proposal already submitted to the UI mailbox.
    lab.ui.pointer_input(PointerEvent::new(
        end,
        PointerKind::Release(PointerButton::Primary),
    ))?;
    assert_eq!(lab.revision(), before);
    lab.session
        .owner
        .borrow_mut()
        .write_field_json(
            before.expected(),
            synth_project_v2::identity::NodeId::try_from(55)?,
            "/cutoff",
            "850",
        )
        .map_err(app_error)?;
    let latest = lab.revision();
    lab.wait("Cutoff 8000 Hz restored")?;
    assert_eq!(lab.revision(), latest);
    assert!(lab.session.audition.held().is_some());
    Ok(())
}

#[test]
fn cutoff_drag_preview_commits_one_undo_step() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let before = lab.revision();
    let first = lab.drag_cutoff(-12.)?;
    let initial = lab.session.audition.status().get()?;
    let end = first.offset(0., -20.)?;
    pointer(&mut lab.ui, end, PointerKind::Move)?;
    let deadline = Instant::now() + Duration::from_secs(5);
    while lab.session.audition.status().get()? == initial {
        assert!(Instant::now() < deadline);
        Driver::new(&mut lab.ui).settle()?;
        std::thread::sleep(Duration::from_millis(2));
    }
    lab.wait("Hz preview")?;
    assert_eq!(lab.revision(), before);
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    lab.wait("Hz applied")?;
    let after = lab.revision();
    assert_eq!(after.ordinal().as_u64(), before.ordinal().as_u64() + 1);
    lab.session
        .owner
        .borrow_mut()
        .core
        .change_history(
            after.expected(),
            synth_project_v2::authoring::operations::HistoryDirection::Undo,
        )
        .map_err(app_error)?;
    lab.wait("Cutoff 1200 Hz applied")?;
    Ok(())
}

#[test]
fn cutoff_drag_and_release_flood_keep_the_latest_value() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let end = lab.drag_cutoff(-16.)?;
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    lab.wait("Hz applied")?;
    assert!(lab.session.audition.held().is_some());
    for hz in 500..560 {
        lab.cutoff(&hz.to_string())?;
    }
    lab.click("keyboard-hold")?;
    for hz in 560..590 {
        lab.cutoff(&hz.to_string())?;
    }
    lab.wait("Released")?;
    lab.wait("Cutoff 589 Hz applied")?;
    lab.stopped()
}

#[test]
fn panic_cancels_pending_cutoff_and_new_preview_rejects_nyquist() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    lab.cutoff("913.0")?;
    lab.session.audition.stop()?;
    lab.wait("Cutoff preview cancelled")?;
    lab.latch()?;
    lab.cutoff("24000.0")?;
    lab.wait("Nyquist")?;
    assert!(
        lab.session
            .audition
            .status()
            .get()?
            .contains("Rendering: Cutoff")
    );
    lab.stopped()
}

#[test]
fn unavailable_edit_stops_cleanly_and_next_press_rebuilds() -> TestResult {
    let candidate =
        serde_json::from_value(crate::audition_tests::spare_filters().map_err(app_error)?)?;
    let mut lab = Lab::mount(Song::of(candidate).map_err(app_error)?)?;
    lab.latch()?;
    lab.wait("filter IDs 55, 56")?;
    lab.cutoff("888")?;
    lab.wait("Cutoff 888 Hz applied")?;
    assert!(
        lab.session
            .audition
            .status()
            .get()?
            .contains("filter IDs 55, 56")
    );
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(
            revision.expected(),
            synth_project_v2::identity::NodeId::try_from(55)?,
            "/cutoff",
            "1001",
        )
        .map_err(app_error)?;
    }
    lab.wait("Press again to rebuild")?;
    lab.stopped()?;
    lab.latch()?;
    lab.cutoff("784")?;
    lab.wait("Cutoff 784 Hz applied")
}

#[test]
fn retrigger_includes_the_edited_tail_without_a_cancellation_warning() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.press()?;
    lab.wait("Rendering")?;
    let (id, note) = lab.session.audition.held().ok_or("note")?;
    lab.up()?;
    lab.wait("Released")?;
    lab.cutoff("732")?;
    assert!(lab.session.audition.press(id, note)?);
    lab.wait("Rendering")?;
    assert!(!lab.session.audition.status().get()?.contains("cancelled"));
    lab.session.audition.pointer_up()?;
    lab.wait("Released")
}

#[test]
#[ignore = "plays A4 on the selected output. Route to an isolated sink first"]
fn routed_keyboard_output() -> TestResult {
    let _guard = crate::app::audition::DEVICE_TEST.lock().unwrap();
    let candidate =
        serde_json::from_value(crate::audition_tests::spare_filters().map_err(app_error)?)?;
    let mut lab = Lab::mount(Song::of(candidate).map_err(app_error)?)?;
    lab.click("audio-status")?;
    assert!(lab.session.audition.audio().get()?);
    let start = Instant::now();
    lab.latch()?;
    eprintln!("First rendered block after {:?}", start.elapsed());
    std::thread::sleep(Duration::from_millis(650));
    let revision = lab.revision();
    let end = lab.drag_cutoff(65.)?;
    eprintln!("During drag: {}", lab.session.audition.status().get()?);
    std::thread::sleep(Duration::from_millis(650));
    assert_eq!(lab.revision(), revision);
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    lab.wait("Cutoff 8000 Hz restored")?;
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(lab.revision(), revision);
    std::thread::sleep(Duration::from_millis(550));
    lab.cutoff("800")?;
    lab.wait("Cutoff 800 Hz applied")?;
    std::thread::sleep(Duration::from_millis(650));
    lab.click("keyboard-hold")?;
    lab.wait("Released")?;
    std::thread::sleep(Duration::from_millis(400));
    lab.latch()?;
    std::thread::sleep(Duration::from_millis(250));
    lab.click("audition-panic")?;
    lab.stopped()?;
    std::thread::sleep(Duration::from_millis(250));
    lab.latch()?;
    std::thread::sleep(Duration::from_millis(250));
    lab.click("audio-status")?;
    lab.stopped()?;
    assert!(!lab.session.audition.audio().get()?);
    std::thread::sleep(Duration::from_millis(250));
    Ok(())
}

#[test]
fn existing_out_of_band_cutoff_is_rejected_before_preview() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.cutoff("24000")?;
    lab.press()?;
    lab.up()?;
    lab.wait("cutoff is outside its executable range")?;
    lab.stopped()
}

impl Lab {
    fn snapshot(&self) -> synth_project_v2::authoring::revision::ProjectSnapshot {
        self.session.owner.borrow().core.snapshot()
    }

    fn history(&mut self, chord: pert_ui::KeyChord) -> TestResult {
        let before = self.revision();
        let mut driver = Driver::new(&mut self.ui);
        driver.chord(chord, KeyCode::KeyZ)?;
        driver.settle()?;
        assert_ne!(
            self.revision(),
            before,
            "{}",
            self.session.nav.status.get()?
        );
        Ok(())
    }

    fn audio(&self) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
        let mut voice = crate::audition_tests::prepare(&self.snapshot()).map_err(app_error)?;
        let mut pcm = vec![0.; 4096];
        voice.press()?;
        for block in pcm.as_chunks_mut::<512>().0 {
            voice.render(block)?;
        }
        assert!(pcm.iter().any(|v| v.abs() > 0.001));
        Ok(pcm)
    }
}

#[test]
fn edit_with_confidence() -> TestResult {
    let dir = tempfile::tempdir()?;
    let mut song = Song::connection_lab().map_err(app_error)?;
    let cable = song.case.take().ok_or("cable")?.cable;
    song.connect(cable).map_err(app_error)?;
    let mut lab = Lab::mount_at(song, Some(dir.path().join("patch.ptz.zip")))?;
    let undo = pert_ui::KeyChord::primary('z');
    let redo = undo.shifted();
    let original = lab.snapshot();
    let initial_audio = lab.audio()?;
    lab.latch()?;
    let first = lab.drag_cutoff(-12.)?;
    let end = first.offset(0., -20.)?;
    pointer(&mut lab.ui, end, PointerKind::Move)?;
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    lab.wait("Hz applied")?;
    let edited = lab.snapshot();
    let audio = lab.audio()?;
    assert!(audio != initial_audio, "Cutoff did not affect A4");
    lab.history(undo)?;
    lab.wait("Cutoff 1200 Hz applied")?;
    assert_eq!(lab.snapshot().document(), original.document());
    lab.history(redo)?;
    assert_eq!(lab.snapshot().document(), edited.document());

    lab.click("connections")?;
    let mut driver = Driver::new(&mut lab.ui);
    driver.type_text("Disconnect Oscillator 1 · Out → Filter 1 · In")?;
    driver.key(KeyCode::Enter)?;
    driver.settle()?;
    lab.stopped()?;
    let disconnected = lab.snapshot();
    assert!(crate::audition_tests::prepare(&disconnected).is_err());
    lab.history(undo)?;
    assert_eq!(lab.snapshot().document(), edited.document());
    lab.history(redo)?;
    assert_eq!(lab.snapshot().document(), disconnected.document());
    lab.history(undo)?;
    assert_eq!(lab.snapshot().document(), edited.document());

    let saved = lab.revision();
    crate::test_files::save_and_reopen(&mut lab.ui, &lab.root).map_err(app_error)?;
    lab.session = lab.commands.session()?;
    lab.root = lab.session.nav.root.borrow().clone().ok_or("new root")?;
    assert_ne!(lab.revision().instance(), saved.instance());
    assert_eq!(lab.snapshot().document(), edited.document());
    assert!(lab.audio()? == audio, "Reopening changed A4");
    let song = &lab.session.owner;
    assert!(!song.borrow().has_unsaved_changes().map_err(app_error)?);
    assert_eq!(song.borrow().core.history_len().map_err(app_error)?, 0);
    assert!(
        song.borrow_mut()
            .write_field_json(
                saved.expected(),
                synth_project_v2::identity::NodeId::try_from(43)?,
                "/cutoff",
                "500",
            )
            .is_err()
    );
    assert_eq!(lab.snapshot().document(), edited.document());
    lab.latch()?;
    lab.click("audition-panic")?;
    lab.stopped()
}

#[test]
fn piano_roll_edits_one_bar_and_loops_the_next_revision() -> TestResult {
    use crate::app::{
        objects::Object,
        phrase::Bar,
        preview::Workspace,
        roll::{LEFT, TOP},
        workspace::{Editor, Visit},
    };
    let dir = tempfile::tempdir()?;
    let mut lab = Lab::mount_at(
        Song::phrase_lab().map_err(app_error)?,
        Some(dir.path().join("bar.ptz.zip")),
    )?;
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Preview(Workspace::Patterns),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;
    lab.click("new-bar")?;
    let Some(Object::Pattern(id)) = lab.session.nav.objects.current(Workspace::Patterns)? else {
        return Err("pattern".into());
    };
    let editor = lab
        .ui
        .find_descendant(&lab.root, "note-editor")?
        .ok_or("roll")?;
    let r = lab.ui.bounds(&editor)?.ok_or("bounds")?;
    let point = |x: f32, y: f32| {
        Point::new(
            r.x() + LEFT + x * (r.width() - LEFT) / 16.,
            r.y() + TOP + y * (r.height() - TOP) / 13.,
        )
    };
    let drag = |lab: &mut Lab, a: Point, b: Point| -> TestResult {
        pointer(&mut lab.ui, a, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut lab.ui, b, PointerKind::Move)?;
        pointer(&mut lab.ui, b, PointerKind::Release(PointerButton::Primary))?;
        Driver::new(&mut lab.ui).settle()?;
        Ok(())
    };
    let a = point(0.5, 3.5)?;
    drag(&mut lab, a, a)?;
    let before = Bar::read(&lab.snapshot(), id)?;
    let (note, first) = before.notes.first().ok_or("missing first note")?;
    assert_eq!(first.pitch.as_u8(), 69);
    lab.click("loop-bar")?;
    lab.wait("Rendering Pattern")?;
    lab.click("loop-bar")?;
    lab.wait("Stop the current loop")?;
    let b = point(2.5, 5.5)?;
    drag(&mut lab, a, b)?;
    drag(&mut lab, point(2.97, 5.5)?, point(5.5, 5.5)?)?;
    let edited = Bar::read(&lab.snapshot(), id)?;
    let (same, tone) = edited.notes.first().ok_or("lost note")?;
    assert_eq!(same, note);
    assert_eq!(
        (
            tone.start.as_u64(),
            tone.pitch.as_u8(),
            tone.length.as_u64()
        ),
        (480, 67, 960)
    );
    lab.wait(&format!("revision {}", lab.revision().ordinal().as_u64()))?;
    let revision = lab.revision();
    lab.click("note-editor-poly")?; // Exercise monophonic overlap rejection.
    let overlap = point(3.5, 3.5)?;
    drag(&mut lab, overlap, overlap)?;
    assert_eq!(lab.revision(), revision);
    lab.history(pert_ui::KeyChord::primary('z'))?;
    assert_eq!(
        Bar::read(&lab.snapshot(), id)?.notes[0].1.length,
        first.length
    );
    lab.history(pert_ui::KeyChord::primary('z').shifted())?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, edited.notes);
    pointer(&mut lab.ui, b, PointerKind::Press(PointerButton::Primary))?;
    pointer(&mut lab.ui, a, PointerKind::Move)?;
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    pointer(&mut lab.ui, a, PointerKind::Release(PointerButton::Primary))?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, edited.notes);
    lab.click("stop-bar")?;
    lab.wait("stopped")?;
    lab.click("loop-bar")?;
    lab.wait("Rendering Pattern")?;
    crate::test_files::save_and_reopen(&mut lab.ui, &lab.root).map_err(app_error)?;
    lab.wait("stopped")?;
    lab.session = lab.commands.session()?;
    lab.root = lab
        .session
        .nav
        .root
        .borrow()
        .clone()
        .ok_or("reopened root")?;
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Object(Object::Pattern(id)),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;
    lab.click("loop-bar")?;
    lab.wait("Rendering Pattern")?;
    lab.click("new-bar")?;
    lab.wait("Project changed outside the playing notes")?;
    assert_eq!(Bar::read(&lab.snapshot(), id)?.notes, edited.notes);
    Ok(())
}

fn arranged_audio(lab: &Lab) -> Result<Vec<u8>, crate::document::Error> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("song.ptz.zip");
    crate::audition_tests::save_fixture(&lab.snapshot(), &path)?;
    let output = dir.path().join("song.wav");
    crate::render_file(
        &path,
        &output,
        synth_core_v2::DeviceSampleRate::DVD_QUALITY,
        synth_project_v2::automation::SongTick::new(4 * crate::app::phrase::BAR.as_u64()),
    )?;
    let bytes = std::fs::read(output)?;
    wav_pcm(&bytes)
}

fn wav_pcm(bytes: &[u8]) -> Result<Vec<u8>, crate::document::Error> {
    // The Studio export uses a 40-byte WAVEFORMATEXTENSIBLE fmt chunk.
    let (header, pcm) = bytes.split_at_checked(68).ok_or("short WAV")?;
    assert_eq!(&header[..4], b"RIFF");
    assert_eq!(&header[8..16], b"WAVEfmt ");
    assert_eq!(&header[16..20], &40u32.to_le_bytes());
    assert_eq!(&header[20..24], &[0xfe, 0xff, 2, 0]);
    assert_eq!(&header[24..28], &48000u32.to_le_bytes());
    assert_eq!(&header[32..36], &[8, 0, 32, 0]);
    assert_eq!(
        &header[44..60],
        &[3, 0, 0, 0, 0, 0, 16, 0, 128, 0, 0, 170, 0, 56, 155, 113]
    );
    assert_eq!(&header[60..64], b"data");
    assert_eq!(&header[64..68], &u32::try_from(pcm.len())?.to_le_bytes());
    Ok(pcm.to_vec())
}

#[test]
fn arrangement_transport_loops_finishes_and_retires_stale_playback() -> TestResult {
    use crate::app::{
        arrangement,
        preview::Workspace,
        workspace::{Editor, Visit},
    };
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Preview(Workspace::Arrangement),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;
    lab.click("play")?;
    lab.wait("Place a pattern")?;
    let id = lab
        .ui
        .find_descendant(&lab.root, "timeline")?
        .ok_or("timeline")?;
    let r = lab.ui.bounds(&id)?.ok_or("bounds")?;
    let point = Point::new(
        r.x() + arrangement::LEFT + 10.,
        r.y() + arrangement::TOP + 10.,
    )?;
    for kind in [
        PointerKind::Press(PointerButton::Primary),
        PointerKind::Release(PointerButton::Primary),
    ] {
        pointer(&mut lab.ui, point, kind)?;
    }
    Driver::new(&mut lab.ui).settle()?;
    let revision = lab.snapshot().revision();
    let position = lab.session.audition.position();
    lab.click("loop-song")?;
    lab.click("play")?;
    lab.wait("Playing arrangement · No audio output")?;
    lab.ui.cancel_input()?;
    lab.click("keyboard-hold")?;
    assert!(lab.session.audition.hold().get()?);
    global_tools::click(&mut lab.ui, &lab.root, "Keyboard")?;
    assert!(!lab.session.audition.hold().get()?);
    assert!(lab.session.audition.playing_arrangement());
    let until = Instant::now() + Duration::from_secs(5);
    let mut previous = 0;
    loop {
        Driver::new(&mut lab.ui).settle()?;
        if let Some(tick) = position.get()? {
            if tick.as_u64() < previous {
                break;
            }
            previous = tick.as_u64();
        }
        assert!(Instant::now() < until, "playhead did not wrap");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(previous > crate::app::phrase::BAR.as_u64() / 2);
    lab.click("loop-song")?;
    lab.wait("Arrangement finished")?;
    assert_eq!(position.get()?, None);
    assert_eq!(revision, lab.snapshot().revision());
    for key in ["stop", "audition-panic"] {
        lab.click("play")?;
        lab.wait("Playing arrangement")?;
        lab.click(key)?;
        lab.wait("Preview stopped")?;
        assert_eq!(position.get()?, None);
    }
    lab.click("play")?;
    lab.wait("Playing arrangement")?;
    lab.history(pert_ui::KeyChord::primary('z'))?;
    lab.wait("Project changed")?;
    assert_eq!(position.get()?, None);
    assert!(lab.snapshot().document().data().placements.is_empty());
    lab.history(pert_ui::KeyChord::primary('z').shifted())?;
    lab.click("play")?;
    lab.wait("Playing arrangement")?;
    replace_document(&mut lab)?;
    lab.wait("Preview stopped")?;
    assert!(!lab.session.audition.playing_arrangement());
    assert_eq!(position.get()?, None);
    Ok(())
}

#[test]
fn arrangement_live_edit_swaps_and_retains_last_valid_plan_on_error() -> TestResult {
    use crate::app::{
        arrangement,
        preview::Workspace,
        workspace::{Editor, Visit},
    };
    use synth_project_v2::graph::NodeDefinition;
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Preview(Workspace::Arrangement),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;

    // Place a pattern in Arrangement and start looping playback.
    let id = lab
        .ui
        .find_descendant(&lab.root, "timeline")?
        .ok_or("timeline")?;
    let r = lab.ui.bounds(&id)?.ok_or("bounds")?;
    let point = Point::new(
        r.x() + arrangement::LEFT + 10.,
        r.y() + arrangement::TOP + 10.,
    )?;
    for kind in [
        PointerKind::Press(PointerButton::Primary),
        PointerKind::Release(PointerButton::Primary),
    ] {
        pointer(&mut lab.ui, point, kind)?;
    }
    Driver::new(&mut lab.ui).settle()?;
    lab.click("loop-song")?;
    lab.click("play")?;
    lab.wait("Playing arrangement")?;

    // 1. Live edit to a patch parameter during arrangement playback swaps seamlessly
    //    without stopping playback.
    let osc_node = lab.snapshot().document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Oscillator(_)))
        .map(|n| n.id)
        .ok_or("missing oscillator")?;
    // 1a. Live quantum-rate edit (oscillator /level) applies on the zero-recompile lane.
    let before_rev = lab.snapshot().revision().ordinal().as_u64();
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(revision.expected(), osc_node, "/level", "0.25")
            .map_err(app_error)?;
    }
    let live_rev = lab.snapshot().revision().ordinal().as_u64();
    assert!(live_rev > before_rev, "field write must advance revision");
    lab.wait("level 0.25 applied")?;
    assert!(lab.session.audition.playing_arrangement());

    // 1b. Structural edit (oscillator /waveform) swaps seamlessly via background compilation
    //     and one-quantum crossfade without stopping playback.
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(revision.expected(), osc_node, "/waveform", "\"Square\"")
            .map_err(app_error)?;
    }
    let updated_rev = lab.snapshot().revision().ordinal().as_u64();
    assert!(updated_rev > live_rev);
    lab.wait(&format!("Arrangement · revision {updated_rev}"))?;
    assert!(lab.session.audition.playing_arrangement());

    // 2. Setting filter cutoff at or above the active device's Nyquist (24 kHz at 48 kHz)
    //    is valid in the rate-independent document, so compilation of the replacement fails,
    //    playback retains the last-valid-plan, and a non-fatal warning is surfaced.
    let filter_node = lab.snapshot().document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .map(|n| n.id)
        .ok_or("missing filter")?;
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(revision.expected(), filter_node, "/cutoff", "24000")
            .map_err(app_error)?;
    }
    lab.wait("Edit pending ·")?;
    assert!(lab.session.audition.playing_arrangement());

    // 3. Undoing restores the cable, swaps the repaired arrangement in, and clears the warning.
    lab.history(pert_ui::KeyChord::primary('z'))?;
    let repaired_rev = lab.snapshot().revision().ordinal().as_u64();
    lab.wait(&format!("Arrangement · revision {repaired_rev}"))?;
    assert!(lab.session.audition.playing_arrangement());
    assert!(
        !lab.session
            .audition
            .status()
            .get()?
            .contains("Edit pending")
    );

    lab.click("stop")?;
    lab.wait("Preview stopped")?;
    Ok(())
}

#[test]
fn live_parameters_and_drag_preview_work_in_pattern_loop_and_arrangement() -> TestResult {
    use crate::app::{
        arrangement,
        preview::Workspace,
        workspace::{Editor, Visit},
    };
    use synth_project_v2::{
        authoring::operations::{ProjectOperation, RoutingEdit},
        graph::NodeDefinition,
        sampling::UnitValue,
    };
    let mut lab = Lab::mount(arrangement::lab().map_err(app_error)?)?;
    // 1. Pattern Loop supports live parameter edits without restarting the loop.
    let pattern_id = lab.snapshot().document().data().patterns[0].id;
    let (instrument_id, filter_node, channel_id) = {
        let snap = lab.snapshot();
        let inst = &snap.document().data().instruments[0];
        let filter = inst
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
            .map(|n| n.id)
            .ok_or("missing filter")?;
        (inst.id, filter, inst.channel.id)
    };
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Object(crate::app::objects::Object::Pattern(pattern_id)),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;
    lab.click("loop-bar")?;
    lab.wait("Rendering Pattern")?;
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(revision.expected(), filter_node, "/resonance", "0.6")
            .map_err(app_error)?;
    }
    crate::song::follow_field(&lab.session.owner, filter_node, "/resonance").map_err(app_error)?;
    lab.wait("resonance 0.6 applied")?;
    // A subsequent note edit must use the live patch and the same loop clock.
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Object(crate::app::objects::Object::Pattern(pattern_id)),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;
    lab.click("note-editor-tracker")?;
    let node = lab
        .ui
        .find_descendant(&lab.root, "note-editor")?
        .ok_or("tracker")?;
    lab.ui.focus(&node)?;
    let before = lab.revision();
    for code in [KeyCode::Home, KeyCode::ArrowRight, KeyCode::Minus] {
        Driver::new(&mut lab.ui).key(code)?;
    }
    assert_ne!(before, lab.revision());
    lab.wait(&format!("revision {}", lab.revision().ordinal().as_u64()))?;
    assert!(lab.session.audition.looping());
    lab.click("stop")?;
    lab.wait("Preview stopped")?;

    // 2. Arrangement playback supports live ChannelMix volume edits + Escape drag-preview
    //    on a non-cutoff dial without modifying document history.
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Preview(Workspace::Arrangement),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;
    let id = lab
        .ui
        .find_descendant(&lab.root, "timeline")?
        .ok_or("timeline")?;
    let r = lab.ui.bounds(&id)?.ok_or("bounds")?;
    let point = Point::new(
        r.x() + arrangement::LEFT + 10.,
        r.y() + arrangement::TOP + 10.,
    )?;
    for kind in [
        PointerKind::Press(PointerButton::Primary),
        PointerKind::Release(PointerButton::Primary),
    ] {
        pointer(&mut lab.ui, point, kind)?;
    }
    Driver::new(&mut lab.ui).settle()?;
    lab.click("loop-song")?;
    lab.click("play")?;
    lab.wait("Playing arrangement")?;

    // Live ChannelMix volume update applies on the zero-recompile lane.
    {
        let mut song = lab.session.owner.borrow_mut();
        let mut mix = song.core.snapshot().document().data().instruments[0]
            .channel
            .mix
            .clone();
        mix.volume = UnitValue::try_from(0.5)?;
        song.apply(ProjectOperation::Routing(RoutingEdit::SetChannelMix {
            instrument: instrument_id,
            channel: channel_id,
            mix,
        }))
        .map_err(app_error)?;
    }
    lab.wait("volume 0.5 applied")?;
    assert!(lab.session.audition.playing_arrangement());

    // A sound-neutral edit (renaming an instrument) and a duplicate Play press must
    // keep the running arrangement synchronized so the next parameter edit stays live.
    {
        let mut song = lab.session.owner.borrow_mut();
        song.apply(ProjectOperation::Instrument(
            synth_project_v2::authoring::operations::InstrumentEdit::SetProperty {
                instrument: instrument_id,
                property: synth_project_v2::authoring::operations::InstrumentProperty::Name(
                    "Saw Lead".into(),
                ),
            },
        ))
        .map_err(app_error)?;
    }
    lab.click("play")?;
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(revision.expected(), filter_node, "/resonance", "0.55")
            .map_err(app_error)?;
    }
    crate::song::follow_field(&lab.session.owner, filter_node, "/resonance").map_err(app_error)?;
    lab.wait("resonance 0.55 applied")?;
    assert!(lab.session.audition.playing_arrangement());

    // Live drag-preview via the real filter resonance dial on the instrument patch canvas
    // previews during arrangement playback and restores on Escape without changing document history.
    lab.session
        .nav
        .show(&mut lab.ui, Editor::Patch, Visit::Open)?;
    Driver::new(&mut lab.ui).settle()?;
    let rev_before_drag = lab.snapshot().revision();
    let card_key = format!("node-{}", filter_node.as_u64());
    let card = lab
        .ui
        .find_descendant(&lab.root, &card_key)?
        .ok_or("filter card")?;
    let knob = within(&lab.ui, &card, "resonance", "knob")?.ok_or("resonance knob")?;
    let inspected = ui_pilot::inspect(&lab.ui, &knob)?;
    let r = lab.ui.bounds(&knob)?.ok_or("resonance bounds")?;
    assert!(
        inspected.visible,
        "resonance knob not visible: bounds={r:?}, details={:?}",
        inspected.details
    );
    let start = r.center();
    let end = start.offset(0., -18.)?;
    pointer(
        &mut lab.ui,
        start,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut lab.ui, end, PointerKind::Move)?;
    lab.wait("resonance")?;
    lab.wait("preview")?;
    assert_eq!(lab.snapshot().revision(), rev_before_drag);
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    lab.wait("resonance 0.55 restored")?;
    pointer(
        &mut lab.ui,
        end,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert_eq!(lab.snapshot().revision(), rev_before_drag);
    assert!(lab.session.audition.playing_arrangement());

    // Dragging cutoff through a valid preview and committing above Nyquist must restore
    // the pre-drag valid cutoff on the running plan instead of stopping arrangement playback.
    let cutoff_knob = within(&lab.ui, &card, "cutoff", "knob")?.ok_or("cutoff knob")?;
    let cutoff_rect = lab.ui.bounds(&cutoff_knob)?.ok_or("cutoff bounds")?;
    let cutoff_start = cutoff_rect.center();
    let cutoff_mid = cutoff_start.offset(0., -16.)?;
    pointer(
        &mut lab.ui,
        cutoff_start,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut lab.ui, cutoff_mid, PointerKind::Move)?;
    lab.wait("Hz preview")?;
    lab.session
        .audition
        .simulate_preview_rate(synth_core_v2::DeviceSampleRate::new(32_000)?);
    let cutoff_high = cutoff_mid.offset(0., -800.)?;
    pointer(&mut lab.ui, cutoff_high, PointerKind::Move)?;
    lab.wait("At or above Nyquist")?;
    pointer(
        &mut lab.ui,
        cutoff_high,
        PointerKind::Release(PointerButton::Primary),
    )?;
    // A restore acknowledgement can replace the revision label in the same frame.
    // Wait for the installed snapshot.
    let committed = lab.snapshot().revision();
    assert_ne!(committed, rev_before_drag);
    lab.wait_for("committed arrangement revision", |session, _| {
        session.audition.running_revision() == Some(committed)
    })?;
    assert!(lab.session.audition.playing_arrangement());

    // After a failed above-Nyquist cutoff commit retains the last valid plan (20000 Hz at 48 kHz),
    // starting another valid cutoff drag and pressing Escape restores the running arrangement's
    // valid baseline instead of leaving the abandoned preview audible.
    lab.session
        .audition
        .simulate_preview_rate(synth_core_v2::DeviceSampleRate::DVD_QUALITY);
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(revision.expected(), filter_node, "/cutoff", "24000")
            .map_err(app_error)?;
    }
    crate::song::follow_field(&lab.session.owner, filter_node, "/cutoff").map_err(app_error)?;
    lab.wait("Edit pending ·")?;
    let cutoff_low = cutoff_start.offset(0., 80.)?;
    pointer(
        &mut lab.ui,
        cutoff_start,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut lab.ui, cutoff_low, PointerKind::Move)?;
    lab.wait("Hz preview")?;
    Driver::new(&mut lab.ui).key(KeyCode::Escape)?;
    lab.wait("Cutoff 20000 Hz restored")?;
    pointer(
        &mut lab.ui,
        cutoff_low,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert!(lab.session.audition.playing_arrangement());

    lab.click("stop")?;
    lab.wait("Preview stopped")?;
    Ok(())
}

#[test]
fn arrange_two_instruments_with_links_and_an_independent_copy() -> TestResult {
    use crate::app::{
        arrangement,
        preview::Workspace,
        roll,
        workspace::{Editor, Visit},
    };
    use synth_project_v2::timeline::Placement;
    let dir = tempfile::tempdir()?;
    let mut lab = Lab::mount_at(
        arrangement::lab().map_err(app_error)?,
        Some(dir.path().join("song.ptz.zip")),
    )?;
    lab.session.nav.show(
        &mut lab.ui,
        Editor::Preview(Workspace::Arrangement),
        Visit::Open,
    )?;
    Driver::new(&mut lab.ui).settle()?;
    let bounds = |lab: &Lab, key: &str| -> Result<pert_ui::Rect, Box<dyn std::error::Error>> {
        let id = lab.ui.find_descendant(&lab.root, key)?.ok_or("editor")?;
        Ok(lab.ui.bounds(&id)?.ok_or("bounds")?)
    };
    let r = bounds(&lab, "timeline")?;
    let click = |lab: &mut Lab, x: f32, y: f32| -> TestResult {
        let point = Point::new(
            r.x() + arrangement::LEFT + x * (r.width() - arrangement::LEFT) / 4.,
            r.y() + arrangement::TOP + y * (r.height() - arrangement::TOP) / 2.,
        )?;
        pointer(
            &mut lab.ui,
            point,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(
            &mut lab.ui,
            point,
            PointerKind::Release(PointerButton::Primary),
        )?;
        Driver::new(&mut lab.ui).settle()?;
        Ok(())
    };
    click(&mut lab, 0.5, 0.5)?;
    click(&mut lab, 1.5, 0.5)?;
    assert_eq!(lab.snapshot().document().data().placements.len(), 2);
    lab.click("independent")?;
    click(&mut lab, 2.5, 0.5)?;
    let copied = lab.snapshot();
    assert_eq!(copied.document().data().patterns.len(), 3);
    lab.history(pert_ui::KeyChord::primary('z'))?;
    assert_eq!(lab.snapshot().document().data().patterns.len(), 2);
    assert_eq!(lab.snapshot().document().data().placements.len(), 2);
    lab.history(pert_ui::KeyChord::primary('z').shifted())?;
    assert_eq!(lab.snapshot().document(), copied.document());
    lab.click("independent")?;
    lab.click("cycle-pattern")?;
    click(&mut lab, 3.5, 1.5)?;
    let before = lab.snapshot();
    let data = before.document().data();
    let mut clips = data
        .placements
        .iter()
        .filter_map(|p| match p {
            Placement::Pattern(p) => Some(p),
            _ => None,
        })
        .collect::<Vec<_>>();
    clips.sort_by_key(|p| p.start);
    assert_eq!(clips.len(), 4);
    assert_eq!(clips[0].pattern, clips[1].pattern);
    assert_ne!(clips[0].pattern, clips[2].pattern);
    assert_ne!(clips[0].track, clips[3].track);
    assert_ne!(clips[0].pattern, clips[3].pattern);
    let source = data
        .patterns
        .iter()
        .find(|p| p.id == clips[0].pattern)
        .ok_or("source")?;
    let copy = data
        .patterns
        .iter()
        .find(|p| p.id == clips[2].pattern)
        .ok_or("copy")?;
    assert!(
        copy.notes
            .iter()
            .all(|n| !source.note_order.contains(&n.id))
    );
    let audio = arranged_audio(&lab).map_err(app_error)?;
    let checkpoints = std::cell::Cell::new(0);
    let cancelled = synth_native_render::owned_patch::jobs::ArrangementPreview::prepare(
        &before,
        synth_core_v2::DeviceSampleRate::DVD_QUALITY,
        || {
            checkpoints.set(checkpoints.get() + 1);
            checkpoints.get() == 4
        },
    )?;
    assert!(cancelled.is_none());
    let preview = synth_native_render::owned_patch::jobs::ArrangementPreview::prepare(
        &before,
        synth_core_v2::DeviceSampleRate::DVD_QUALITY,
        || false,
    )?
    .ok_or("cancelled preview")?;
    for bar in 0..4 {
        let frame = synth_engine_v2::time::FrameCount::new(bar * 96_000);
        assert_eq!(
            preview.position(frame)?.as_u64(),
            bar * crate::app::phrase::BAR.as_u64()
        );
    }
    assert!(
        preview
            .stereo()
            .iter()
            .flatten()
            .flat_map(|sample| sample.to_le_bytes())
            .eq(audio.iter().copied())
    );
    click(&mut lab, 0.5, 0.5)?;
    let grid = bounds(&lab, "embedded-roll")?;
    let cell = |row: f32| {
        Point::new(
            grid.x() + roll::LEFT + 0.5 * (grid.width() - roll::LEFT) / 16.,
            grid.y() + roll::TOP + row * (grid.height() - roll::TOP) / 13.,
        )
    };
    pointer(
        &mut lab.ui,
        cell(12.5)?,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(&mut lab.ui, cell(9.5)?, PointerKind::Move)?;
    pointer(
        &mut lab.ui,
        cell(9.5)?,
        PointerKind::Release(PointerButton::Primary),
    )?;
    Driver::new(&mut lab.ui).settle()?;
    let after = lab.snapshot();
    assert_ne!(after.revision(), before.revision());
    assert!(after.document().data().patterns.contains(copy));
    let changed = arranged_audio(&lab).map_err(app_error)?;
    // 48 kHz, stereo f32, two seconds per bar. Compare the first note
    // after onset, excluding the previous bar's boundary.
    let bar = 96_000 * 8;
    for i in 0..4 {
        let range = i * bar + 8000..i * bar + 96000;
        assert!(audio[range.clone()].iter().any(|b| *b != 0));
        assert_eq!(audio[range.clone()] != changed[range], i < 2, "bar {i}");
    }
    lab.click("later")?;
    lab.click("remove-placement")?;
    assert_eq!(lab.revision(), after.revision(), "offscreen removal");
    lab.click("earlier")?;
    lab.click("remove-placement")?;
    assert_eq!(lab.snapshot().document().data().placements.len(), 3);
    assert_eq!(
        lab.snapshot().document().data().patterns,
        after.document().data().patterns
    );
    lab.history(pert_ui::KeyChord::primary('z'))?;
    crate::test_files::save_and_reopen(&mut lab.ui, &lab.root).map_err(app_error)?;
    lab.session = lab.commands.session()?;
    assert_ne!(lab.revision().instance(), after.revision().instance());
    assert_eq!(lab.snapshot().document(), after.document());
    Ok(())
}

#[test]
fn module_list_reveals_the_card_without_moving_it_in_the_project() -> TestResult {
    let mut lab = Lab::open(false)?;
    let before = lab.revision();
    let list = lab
        .ui
        .find_descendant(&lab.root, "module-tree")?
        .ok_or("list")?;
    let row = lab.ui.find(&list, &["module-node-46"])?.ok_or("output")?;
    let views = lab
        .ui
        .find_descendant(&lab.root, "canvas")?
        .ok_or("views")?;
    let canvas = lab
        .ui
        .find_descendant(&views, "instrument-23")?
        .ok_or("canvas")?;
    let card = lab.ui.find(&canvas, &["node-46"])?.ok_or("card")?;
    let panels = lab.session.projection.panels.clone();
    for _ in 0..2 {
        Driver::new(&mut lab.ui).click(&row)?;
        Driver::new(&mut lab.ui).settle()?;
        assert!(panels.is_expanded("inspector")?);
        assert_eq!(canvas_trace(&lab.ui)?.1, "node-46");
        let view = lab.ui.bounds(&canvas)?.ok_or("canvas bounds")?;
        let bounds = lab.ui.bounds(&card)?.ok_or("card bounds")?;
        assert!(
            (view.x() + (view.width() - bounds.width()).max(0.) / 2. - bounds.x()).abs() < 1.,
            "{view:?} {bounds:?}"
        );
        assert_eq!(lab.revision(), before);
        panels.collapse("inspector")?;
        Driver::new(&mut lab.ui).settle()?;
    }
    lab.session
        .projection
        .selection
        .set_active(Some("module-node-42".into()))?;
    Driver::new(&mut lab.ui).settle()?;
    panels.collapse("inspector")?;
    Driver::new(&mut lab.ui).settle()?;
    let selected = lab
        .ui
        .find(&list, &["module-node-42"])?
        .ok_or("oscillator")?;
    Driver::new(&mut lab.ui).click(&selected)?;
    Driver::new(&mut lab.ui).settle()?;
    assert!(panels.is_expanded("inspector")?);
    assert_eq!(canvas_trace(&lab.ui)?.1, "node-42");
    panels.collapse("inspector")?;
    Driver::new(&mut lab.ui).settle()?;
    lab.ui.reveal_and_focus(&list)?;
    let mut driver = Driver::new(&mut lab.ui);
    driver.key(KeyCode::Enter)?;
    driver.settle()?;
    assert!(panels.is_expanded("inspector")?);
    assert_eq!(canvas_trace(&lab.ui)?.1, "node-42");
    assert_eq!(lab.revision(), before);
    Ok(())
}

#[test]
fn inspector_follows_pins_and_edits_the_selected_module() -> TestResult {
    let mut lab = Lab::open(false)?;
    let panels = lab.session.projection.panels.clone();
    let select = |lab: &mut Lab, key: &str| -> TestResult {
        let tree = lab
            .ui
            .find_descendant(&lab.root, "module-tree")?
            .ok_or("tree")?;
        let row = lab.ui.find(&tree, &[key])?.ok_or("row")?;
        Driver::new(&mut lab.ui).click(&row)?;
        Driver::new(&mut lab.ui).settle()?;
        Ok(())
    };
    let title = |lab: &mut Lab| -> Result<String, Box<dyn std::error::Error>> {
        let id = lab
            .ui
            .find_descendant(&lab.root, "inspect-title")?
            .ok_or("title")?;
        Ok(Driver::new(&mut lab.ui)
            .semantics(&id)?
            .name
            .ok_or("title text")?)
    };
    select(&mut lab, "module-node-42")?;
    assert!(panels.is_expanded("inspector")?);
    assert!(title(&mut lab)?.contains("Oscillator"));
    let choose_mode = |lab: &mut Lab, index| -> TestResult {
        let menu = lab
            .ui
            .find_descendant(&lab.root, "inspector-mode")?
            .ok_or("mode menu")?;
        let mut driver = Driver::new(&mut lab.ui);
        let trigger = driver.exposed_part(&menu, "trigger")?;
        let items = driver.exposed_part(&menu, "items")?;
        driver.click(&trigger)?;
        driver.click_item(&items, index)?;
        driver.settle()?;
        Ok(())
    };
    choose_mode(&mut lab, 1)?;
    panels.collapse("inspector")?;
    Driver::new(&mut lab.ui).settle()?;
    let card = lab
        .ui
        .find_descendant(&lab.root, "node-43")?
        .ok_or("card")?;
    let rect = lab.ui.bounds(&card)?.ok_or("card bounds")?;
    let point = Point::new(rect.x() + 28., rect.y() + 10.)?;
    pointer(
        &mut lab.ui,
        point,
        PointerKind::Press(PointerButton::Primary),
    )?;
    pointer(
        &mut lab.ui,
        point,
        PointerKind::Release(PointerButton::Primary),
    )?;
    assert!(panels.is_expanded("inspector")?);
    assert!(title(&mut lab)?.contains("Filter"));
    choose_mode(&mut lab, 2)?;
    select(&mut lab, "module-node-42")?;
    assert!(title(&mut lab)?.contains("Filter"));
    check_inspector_pages(&mut lab)?;
    let body = lab
        .ui
        .find_descendant(&lab.root, "inspector-body")?
        .ok_or("inspector")?;
    let row = lab
        .ui
        .find_descendant(&body, "inspect-module-node-43/parameters/cutoff")?
        .ok_or("cutoff")?;
    let value = lab.ui.find_descendant(&row, "value")?.ok_or("value")?;
    // Inspector numbers and selectors share a full-width value column.
    let mode = lab
        .ui
        .find_descendant(&body, "inspect-module-node-43/parameters/mode")?
        .ok_or("mode")?;
    let selector = lab
        .ui
        .find_descendant(&mode, "selector")?
        .ok_or("selector")?;
    let number = lab.ui.bounds(&value)?.ok_or("number bounds")?;
    let choice = lab.ui.bounds(&selector)?.ok_or("selector bounds")?;
    assert!((number.x() - choice.x()).abs() < 1.);
    assert!((number.width() - choice.width()).abs() < 1.);
    assert!((number.height() - choice.height()).abs() < 1.);
    let mut driver = Driver::new(&mut lab.ui);
    driver.click(&value)?;
    driver.type_text("825")?;
    driver.key(KeyCode::Enter)?;
    driver.settle()?;
    let filter = synth_project_v2::identity::NodeId::try_from(43)?;
    assert_eq!(
        lab.session
            .owner
            .borrow()
            .read_field(filter, "/cutoff")
            .map_err(app_error)?["native_value"],
        825.
    );
    lab.history(pert_ui::KeyChord::primary('z'))?;
    assert_eq!(
        lab.session
            .owner
            .borrow()
            .read_field(filter, "/cutoff")
            .map_err(app_error)?["native_value"],
        1200.
    );
    assert!(title(&mut lab)?.contains("Filter"));
    choose_mode(&mut lab, 0)?;
    select(&mut lab, "module-node-42")?;
    assert!(title(&mut lab)?.contains("Oscillator"));
    Ok(())
}

fn check_inspector_pages(lab: &mut Lab) -> TestResult {
    let tabs = lab
        .ui
        .find_descendant(&lab.root, "inspect-tabs")?
        .ok_or("tabs")?;
    for (page, item) in [
        ("routing", "edge-49"),
        ("metadata", "identity"),
        ("details", "field-43/cutoff"),
        ("values", "inspect-fields"),
    ] {
        lab.ui.reveal_child(&tabs, page)?;
        Driver::new(&mut lab.ui).settle()?;
        let content = lab
            .ui
            .find_descendant(&tabs, item)?
            .ok_or("missing inspector section")?;
        assert!(ui_pilot::inspect(&lab.ui, &content)?.visible);
        assert!(
            lab.ui.validation_report().issues.is_empty(),
            "{page} {:?}",
            lab.ui.validation_report().issues
        );
    }
    Ok(())
}
