//! Cold GUI controls over ADR-0098's existing native input custodian.
use super::*;
use crate::lowering::app::{
    MixedPcmCapture, MixedPcmInterruption, MixedPcmStatus, NativePcmDevice, NativePcmStatus,
};
use synth_core::audio::BufferSize;

/// A refreshed list owns its actual process-local handles. Names are labels only.
pub(super) struct InputSelection<D = NativePcmDevice> {
    devices: Vec<(String, D)>,
    selected: Option<(String, D)>,
    error: Option<String>,
}

impl<D> Default for InputSelection<D> {
    fn default() -> Self {
        Self {
            devices: Vec::new(),
            selected: None,
            error: None,
        }
    }
}

impl InputSelection {
    fn refresh(&mut self) {
        self.clear();
        match NativePcmDevice::alsa_inputs() {
            Ok(devices) => {
                for device in devices {
                    match device.selection_label() {
                        Ok(name) => self.devices.push((name, device)),
                        Err(error) => self.error = Some(error.to_string()),
                    }
                }
                if self.devices.is_empty() && self.error.is_none() {
                    self.error = Some("No ALSA input devices found".to_owned());
                }
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }
}

impl<D> InputSelection<D> {
    fn clear(&mut self) {
        self.devices.clear();
        self.selected = None;
        self.error = None;
    }

    fn choose(&mut self, index: usize) {
        // This transient menu position is resolved immediately to the retained handle.
        if index < self.devices.len() {
            let selected = self.devices.remove(index);
            if let Some(previous) = self.selected.replace(selected) {
                self.devices.push(previous);
            }
        }
    }
}

fn capture_ui(ui: &mut egui::Ui, capture: &MixedPcmCapture) {
    let status = match capture.status() {
        MixedPcmStatus::Capturing => "Capturing audio",
        MixedPcmStatus::AwaitingSource => "Waiting for input shutdown; capture retained",
        MixedPcmStatus::Complete => "Audio capture complete",
        MixedPcmStatus::Interrupted(reason) => match reason {
            MixedPcmInterruption::CaptureGap => {
                "Audio capture interrupted: storage limit or missing frames"
            }
            MixedPcmInterruption::SourceFault => "Audio capture interrupted: input fault",
            MixedPcmInterruption::SessionEnded => "Audio capture ended with its playback session",
            MixedPcmInterruption::DeviceLost => "Audio capture interrupted: device lost",
            MixedPcmInterruption::SourceDestroyed => {
                "Audio capture interrupted: input source destroyed"
            }
        },
    };
    ui.label(status);
    let counters = capture.monitor_counters();
    ui.label(format!(
        "Monitor: {} dropped, {} silent frames; {} buffered",
        counters.dropped.as_u64(),
        counters.silent.as_u64(),
        capture.buffered_monitor_frames().as_u64()
    ));
    if let Some(take) = capture.take() {
        ui.label(format!(
            "Retained PCM: {} source frames",
            take.frames().as_u64()
        ));
    }
}

fn native_diagnostics(status: NativePcmStatus) -> Vec<&'static str> {
    let mut messages = Vec::new();
    for (present, message) in [
        (
            status.shutdown_pending,
            "Input shutdown pending; storage retained",
        ),
        (status.device_lost, "Input device lost"),
        (
            status.source_fault,
            "Input source fault; capture interrupted",
        ),
        (status.callback_panicked, "Input worker panicked"),
        (status.return_failed, "Input source return failed"),
        (status.realtime_denied, "Input realtime scheduling denied"),
        (status.callback_closed, "Input callback closed"),
    ] {
        if present {
            messages.push(message);
        }
    }
    messages
}

trait InputEntry {
    fn suspend_midi(&mut self);
    fn silence(&mut self) -> bool;
    fn restore_midi(&mut self);
}

/// MIDI stays suspended only when a complete input/plan installation succeeds.
fn enter_input<H: InputEntry>(
    host: &mut H,
    install: impl FnOnce(&mut H) -> Result<(), String>,
) -> Result<(), String> {
    host.suspend_midi();
    let result = if host.silence() {
        install(host)
    } else {
        Err("Could not stop V1 playback".to_owned())
    };
    if result.is_err() {
        host.restore_midi();
    }
    result
}

impl InputEntry for SynthApp {
    fn suspend_midi(&mut self) {
        self.v2.midi_port = self.midi_handler.disconnect();
    }
    fn silence(&mut self) -> bool {
        self.silence_v1()
    }
    fn restore_midi(&mut self) {
        self.reconnect_midi();
    }
}

impl SynthApp {
    pub(super) fn render_native_input(&mut self, ui: &mut egui::Ui) {
        if let Some(switch) = &self.v2.switch
            && switch.native_pcm_status().is_some_and(|status| {
                status.shutdown_pending
                    || status.device_lost
                    || status.source_fault
                    || status.callback_panicked
                    || status.return_failed
            })
        {
            ui.label(if switch.native_pcm_owned() {
                "Audio input needs attention"
            } else {
                "Previous audio input reported a fault"
            });
        }
        ui.menu_button("Audio input", |ui| {
            ui.label("Linux ALSA input and mixed playback");
            ui.label("Finite session capture: up to one second. Not saved to the project.");
            let refusal = self.v2.switch.as_ref().map_or(
                Some("V2 playback is unavailable"),
                SongSwitch::native_pcm_start_refusal,
            );
            let available = refusal.is_none();
            ui.add_enabled_ui(available, |ui| {
                if ui.button("Refresh inputs").clicked() {
                    self.v2.native_input.refresh();
                }
                let selection = &mut self.v2.native_input;
                let mut chosen = None;
                for (index, (name, _)) in selection.devices.iter().enumerate() {
                    if ui.selectable_label(false, name).clicked() {
                        chosen = Some(index);
                    }
                }
                if let Some(index) = chosen {
                    selection.choose(index);
                }
                if let Some((name, _)) = &selection.selected {
                    ui.label(format!("Selected: {name}"));
                }
                if ui
                    .add_enabled(
                        selection.selected.is_some(),
                        egui::Button::new("Start input and mixed playback"),
                    )
                    .clicked()
                {
                    self.start_native_input();
                }
            });
            if let Some(reason) = refusal {
                ui.label(reason);
            }
            if let Some(error) = &self.v2.native_input.error {
                ui.label(error);
            }
            if let Some(switch) = &mut self.v2.switch {
                if let Some(status) = switch.native_pcm_status() {
                    ui.label(if switch.native_pcm_stream_owned() {
                        "Current input diagnostics"
                    } else if switch.native_pcm_owned() {
                        "Input stopped; capture return pending"
                    } else {
                        "Previous input diagnostics"
                    });
                    if ui
                        .add_enabled(
                            switch.native_pcm_stream_owned(),
                            egui::Button::new("Stop input"),
                        )
                        .clicked()
                    {
                        switch.stop_native_pcm();
                    }
                    for message in native_diagnostics(status) {
                        ui.label(message);
                    }
                }
                if let Some(capture) = switch.mixed_pcm() {
                    capture_ui(ui, capture);
                }
                for result in switch.retired_mixed_recordings() {
                    if let Some(capture) = result.pcm() {
                        ui.push_id(result.recording().session().as_u64(), |ui| {
                            ui.collapsing("Retained audio session", |ui| capture_ui(ui, capture));
                        });
                    }
                }
            }
        });
    }

    fn start_native_input(&mut self) {
        self.v2.native_input.error = None;
        let result = self.prepare_native_input();
        if let Err(error) = result {
            self.dialog_state.set_status(error.clone());
            self.v2.native_input.error = Some(error);
        }
    }

    fn prepare_native_input(&mut self) -> Result<(), String> {
        if let Some(reason) = self.v2.switch.as_ref().map_or(
            Some("V2 playback is unavailable"),
            SongSwitch::native_pcm_start_refusal,
        ) {
            return Err(reason.to_owned());
        }
        let instrument = self
            .active_instrument_id
            .ok_or_else(|| "Select a live instrument before starting audio input".to_owned())?;
        let (_, device) = self
            .v2
            .native_input
            .selected
            .as_ref()
            .ok_or_else(|| "Select an ALSA input first".to_owned())?;
        let config = device
            .one_second_configuration(BufferSize::MEDIUM)
            .map_err(|error| error.to_string())?;
        let device = device.clone();
        let Some(mut switch) = self.v2.switch.take() else {
            return Err("V2 playback is unavailable".to_owned());
        };
        switch.track_identity_source(std::sync::Arc::clone(self.session.state()));
        let result = enter_input(self, |app| {
            let revision = app.audible_revision();
            let result = switch.enable_mixed_with_native_pcm_from(
                || app.create_project_from_app(),
                instrument,
                device,
                config,
            );
            if result.is_ok() {
                app.v2.revision = Some(revision);
            }
            result
        });
        self.show_v2_notices(&mut switch);
        self.cache_v2_view(&switch);
        self.v2.switch = Some(switch);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_labels_select_actual_handles_and_refresh_invalidates_them() {
        #[derive(Debug, PartialEq, Eq)]
        struct Handle(u8);
        let mut selection = InputSelection {
            devices: vec![
                ("Input".to_owned(), Handle(1)),
                ("Input".to_owned(), Handle(2)),
            ],
            ..InputSelection::default()
        };
        selection.choose(1);
        assert_eq!(selection.selected.as_ref().unwrap().1, Handle(2));
        selection.choose(0);
        assert_eq!(selection.selected.as_ref().unwrap().1, Handle(1));
        assert_eq!(selection.devices[0].1, Handle(2));
        selection.clear();
        assert!(selection.selected.is_none());
        assert!(selection.devices.is_empty());
    }

    #[test]
    fn refused_entry_restores_midi_and_never_installs_after_a_failed_v1_stop() {
        struct Host {
            can_stop: bool,
            suspended: bool,
            installs: usize,
        }
        impl InputEntry for Host {
            fn suspend_midi(&mut self) {
                self.suspended = true;
            }
            fn silence(&mut self) -> bool {
                self.can_stop
            }
            fn restore_midi(&mut self) {
                self.suspended = false;
            }
        }
        for can_stop in [false, true] {
            let mut host = Host {
                can_stop,
                suspended: false,
                installs: 0,
            };
            let result = enter_input(&mut host, |host| {
                assert!(host.suspended);
                host.installs += 1;
                Err("injected native installation refusal".to_owned())
            });
            assert!(result.is_err());
            assert!(!host.suspended);
            assert_eq!(host.installs, usize::from(can_stop));
        }
        let mut host = Host {
            can_stop: true,
            suspended: false,
            installs: 0,
        };
        assert!(enter_input(&mut host, |_| Ok(())).is_ok());
        assert!(host.suspended);
    }
}
