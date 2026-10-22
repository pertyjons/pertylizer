//! Software MIDI CC input through the actual mixed application's controller lane.

use super::*;
use crate::gui::widgets::{labeled_row, suffix_slider, unit_drag_value};
use crate::lowering::{app::SoftwareSource, midi_cc::MidiCcSelector};
use synth_core::{MidiCcNumber, MidiChannel};

/// A process-local input selection; moving a control never changes the saved project.
#[derive(Default)]
pub(super) struct InputControl {
    channel: MidiChannel,
    controller: Option<MidiCcNumber>,
}

impl InputControl {
    /// Return a MIDI packet only for an explicit send or a changed value. Selecting another
    /// cell reads its retained input without sending the previous cell's value into it.
    fn show(&mut self, ui: &mut egui::Ui, switch: &SongSwitch) -> Option<[u8; 3]> {
        labeled_row(ui, "Channel", |ui| {
            let mut channel = self.channel.as_u8();
            if unit_drag_value(ui, &mut channel, 1..=16, 1.0, "").changed() {
                self.channel = MidiChannel::new(channel);
            }
        });
        labeled_row(ui, "Controller", |ui| {
            egui::ComboBox::from_id_salt("software_midi_cc_number")
                .selected_text(self.controller.map_or_else(
                    || "Choose controller".to_owned(),
                    |controller| format!("CC {}", controller.as_u8()),
                ))
                .show_ui(ui, |ui| {
                    for number in 0..=127 {
                        // All Notes Off is a command, not a Mod Grid controller value.
                        if number == 123 {
                            continue;
                        }
                        match MidiCcNumber::new(number) {
                            Some(controller) => {
                                ui.selectable_value(
                                    &mut self.controller,
                                    Some(controller),
                                    format!("CC {number}"),
                                );
                            }
                            None => {
                                ui.label("Invalid MIDI controller number");
                            }
                        }
                    }
                });
        });
        let controller = self.controller?;
        let Some(selector) =
            MidiCcSelector::from_saved(controller.as_u8(), Some(self.channel.as_index()))
        else {
            ui.label("Invalid MIDI controller or channel");
            return None;
        };
        // MIDI's seven-bit representation is local to this packet boundary. A retained
        // normalized value is in [0, 1], so rounding its product with 127 fits in a byte.
        let mut value = switch
            .mixed_control_value(selector)
            .map_or(0, |value| (value.as_f32() * 127.0).round() as u8);
        let changed = labeled_row(ui, "Input value", |ui| {
            suffix_slider(ui, &mut value, 0..=127, "")
        })
        .inner
        .changed();
        let send = ui.button("Send").clicked();
        if changed || send {
            Some([0xB0 | self.channel.as_index(), controller.as_u8(), value])
        } else {
            None
        }
    }
}

impl SynthApp {
    pub(super) fn render_software_controller(&mut self, ui: &mut egui::Ui) {
        let Some(mut switch) = self.v2.switch.take() else {
            return;
        };
        if switch.mixed_active() {
            ui.menu_button("MIDI CC", |ui| {
                if let Some(bytes) = self.v2.controller_input.show(ui, &switch) {
                    switch.mixed_control_change(SoftwareSource::OnScreenKeyboard, bytes);
                }
                ui.label("Software input for Mod Grid MIDI CC sources");
            });
            self.show_v2_notices(&mut switch);
        }
        self.v2.switch = Some(switch);
    }
}
