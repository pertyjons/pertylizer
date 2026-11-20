//! Mixer view (Channel-strip-C, Phase 7b).
//!
//! A dedicated console-style view: one vertical channel strip per sequencer
//! track (instrument label, sends, pan, mute/solo, volume fader, level meter),
//! one strip per return bus (inserts editor, pan, mute, volume, level meter),
//! and a master strip. Faders/pan/mute/solo/send levels are stored in the
//! `Song` and read live by the engine each block (Model C), so the view simply
//! mutates `song.write()`. Return-bus creation/removal additionally allocates/
//! frees the engine-side runtime channel via `CreateReturnBus`/`RemoveReturnBus`,
//! and return inserts are edited through the `*ReturnEffect*` commands.
//!
//! Per-channel post-fader peak levels are read from the engine
//! (`EngineHandle::channel_peak`/`return_peak`) and lightly smoothed for display.
//! Channel (instrument) inserts are edited in the Rack's patch editor — the
//! mixer offers a jump-to-Rack button — to avoid duplicating that editor; return
//! busses have no other editor, so their inserts are edited inline here.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use eframe::egui::{self, Color32, RichText};

use synth_core::ModuleParam;
use synth_core::{BipolarValue, Gain, ModuleType, NormalizedValue, Param};
use synth_engine::{EngineCommand, EngineHandle, InstrumentId, ModuleId};
use synth_sequencer::{ReturnBusId, TrackId, TrackSend};

use crate::gui::module_panel::category_color;
use crate::gui::theme::theme;
use crate::undo::{
    EffectChain, EffectSnapshot, GestureStart, MixerValue, TrackMixerParam, UndoAction,
};

// --- Mixer view palette ---
/// Clip-warning header tint (used by the layout-measurement tests).
#[cfg(test)]
const CLIP_WARN_ORANGE: Color32 = Color32::from_rgb(200, 120, 40);
use crate::gui::widgets::{
    CaptionTone, ModuleCard, bypass_toggle, caption, icon_button, level_color, mute_toggle,
    solo_toggle, strong_label,
};

/// Width of a single channel strip, in points. Uses the `ModuleWidth::Medium`
/// bucket (256 px) — the same defined module widths the patch editor uses — so
/// the shared module header fits its title plus the right-aligned mute/solo/link
/// icons, with comfortable room for the strip's sends and controls.
const STRIP_WIDTH: f32 = synth_core::ModuleWidth::Medium.module_px();
/// Width of a return-bus insert module (and thus the return column), in points.
/// Uses the same `ModuleWidth::Medium` bucket as its parent strip so the shared
/// Rack parameter widgets (knobs, labelled sliders, dropdowns) get room.
const INSERT_WIDTH: f32 = synth_core::ModuleWidth::Medium.module_px();
/// Height of the big volume fader (and the level meter beside it), in points.
const FADER_HEIGHT: f32 = 160.0;
/// Width of the level-meter bar, in points.
const METER_WIDTH: f32 = 7.0;
/// Per-frame release factor for the smoothed meter (fast attack, slow release).
const METER_RELEASE: f32 = 0.82;

/// Effect types offered in the return-bus "add insert" picker. These all have a
/// `module_factory::create_effect` implementation.
const RETURN_FX: &[ModuleType] = &[
    ModuleType::Reverb,
    ModuleType::Delay,
    ModuleType::Chorus,
    ModuleType::Phaser,
    ModuleType::Flanger,
    ModuleType::Eq,
    ModuleType::Compressor,
    ModuleType::Distortion,
    ModuleType::Limiter,
    ModuleType::MidSide,
    ModuleType::BbdDelay,
    ModuleType::EnsembleChorus,
    ModuleType::ShimmerReverb,
];

/// UI state for the mixer view (rename buffer + smoothed meter levels).
#[derive(Default)]
pub struct MixerViewState {
    /// In-progress return-bus rename: `(id, edit buffer)`.
    editing_return_name: Option<(ReturnBusId, String)>,
    /// Smoothed meter level per channel, keyed by `InstrumentId`.
    channel_meter_smooth: HashMap<u64, f32>,
    /// Smoothed meter level per return bus, keyed by `ReturnBusId`.
    return_meter_smooth: HashMap<u64, f32>,
}

/// An action the mixer view asks the host to perform after rendering.
pub enum MixerViewAction {
    /// Open the Rack patch editor focused on this track's instrument (to edit
    /// the channel's insert effects, which live on the instrument).
    EditChannelFx(InstrumentId),
}

/// A track channel strip, snapshotted from the song under a short read lock.
struct ChannelSnapshot {
    id: TrackId,
    name: String,
    color: Color32,
    instrument: InstrumentId,
    volume: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    /// Per return bus: (id, send level (0.0 = no send), pre-fader flag, enabled flag).
    sends: Vec<(ReturnBusId, f32, bool, bool)>,
}

/// A return-bus strip snapshot.
struct ReturnSnapshot {
    id: ReturnBusId,
    name: String,
    color: Color32,
    volume: f32,
    pan: f32,
    mute: bool,
    solo: bool,
    /// Bus-to-bus sends from this return: (target, level, enabled).
    sends: Vec<(ReturnBusId, f32, bool)>,
}

/// One insert effect on a return bus, cloned from the engine snapshot for
/// lock-free rendering.
#[derive(Clone)]
struct EffectInfo {
    module_id: ModuleId,
    module_type: ModuleType,
    params: Vec<Param>,
    bypassed: bool,
}

/// Everything the mixer needs for one frame.
struct MixerSnapshot {
    channels: Vec<ChannelSnapshot>,
    returns: Vec<ReturnSnapshot>,
    return_ids: Vec<(ReturnBusId, String)>,
}

/// Deferred mutations that change the set of return busses (applied after the
/// render pass to avoid touching the song mid-iteration).
enum MixerMutation {
    CreateReturn,
    DeleteReturn(ReturnBusId),
}

/// Draw the mixer view. Returns an action for the host to handle (e.g. jumping
/// to the Rack to edit a channel's inserts).
pub(crate) fn draw_mixer_view(
    ui: &mut egui::Ui,
    handle: &mut EngineHandle,
    song: &Arc<synth_sequencer::SharedSong>,
    instruments: &[crate::gui::instrument_rack::InstrumentUiState],
    state: &mut MixerViewState,
    undo: &mut crate::undo::MixerUndo<'_>,
) -> Option<MixerViewAction> {
    let t = theme();

    // Meters animate while this view is visible. ~30 fps is plenty for level
    // ballistics and avoids pinning the whole app at the display refresh rate.
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(33));

    let Some(snapshot) = collect_snapshot(song) else {
        // Audio thread holds the write lock this frame; skip silently.
        return None;
    };

    // Clone the return-effect chains out of shared state so the inserts editor
    // can read them without holding the lock while we mutably borrow `handle`.
    let return_effects: HashMap<ReturnBusId, Vec<EffectInfo>> = {
        let guard = handle.state.return_bus_effects.read();
        guard
            .iter()
            .map(|bus| {
                let fx = bus
                    .effects
                    .iter()
                    .map(|e| EffectInfo {
                        module_id: e.module_id,
                        module_type: e.module_type,
                        params: e.parameters.clone(),
                        bypassed: e.bypassed,
                    })
                    .collect();
                (bus.id, fx)
            })
            .collect()
    };

    // Master effect chain, cloned out of shared state for the master strip.
    let master_effects: Vec<EffectInfo> = handle
        .state
        .master_effects
        .read()
        .iter()
        .map(|e| EffectInfo {
            module_id: e.module_id,
            module_type: e.module_type,
            params: e.parameters.clone(),
            bypassed: e.bypassed,
        })
        .collect();

    let mut mutation: Option<MixerMutation> = None;
    let mut action: Option<MixerViewAction> = None;

    // Fill the view background with the theme's panel color — this view draws
    // straight into the frame's central area, which is otherwise unfilled.
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(t.colors.bg_panel))
        .show(ui, |ui| {
            // ── Toolbar ──
            super::toolbar::top(ui, "mixer_toolbar", |ui| {
                strong_label(ui, "Mixer", Some(t.colors.text_primary));
                ui.add_space(t.spacing.lg);
                if ui
                    .button(RichText::new("+ Return Bus").color(t.colors.accent_green))
                    .on_hover_text("Create a new effect-send return bus")
                    .clicked()
                {
                    mutation = Some(MixerMutation::CreateReturn);
                }
            });

            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        for ch in &snapshot.channels {
                            let eng_id = instruments
                                .iter()
                                .find(|i| i.id.as_u64() == ch.instrument.as_u64())
                                .map(|i| i.id);
                            if draw_channel_strip(
                                ui,
                                ch,
                                &snapshot.return_ids,
                                song,
                                handle,
                                eng_id,
                                state,
                                undo,
                            ) {
                                action = Some(MixerViewAction::EditChannelFx(ch.instrument));
                            }
                        }

                        if !snapshot.returns.is_empty() {
                            ui.separator();
                        }

                        for rb in &snapshot.returns {
                            let fx = return_effects.get(&rb.id).cloned().unwrap_or_default();
                            if draw_return_strip(
                                ui,
                                rb,
                                song,
                                handle,
                                &fx,
                                &snapshot.return_ids,
                                state,
                                undo,
                            ) {
                                mutation = Some(MixerMutation::DeleteReturn(rb.id));
                            }
                        }

                        ui.separator();

                        draw_master_strip(ui, handle, &master_effects, undo);
                    });
                });
        });

    if let Some(mutation) = mutation {
        apply_mutation(mutation, handle, song, undo);
    }
    action
}

/// Collect a render snapshot under a short read lock (released on return).
fn collect_snapshot(song: &Arc<synth_sequencer::SharedSong>) -> Option<MixerSnapshot> {
    let song = song.try_read()?;

    let return_ids: Vec<(ReturnBusId, String)> = song
        .return_busses()
        .iter()
        .map(|b| (b.id, b.name.clone()))
        .collect();

    let channels = song
        .tracks()
        .map(|tr| {
            let sends = return_ids
                .iter()
                .map(|(rid, _)| {
                    tr.sends
                        .iter()
                        .find(|s| s.target == *rid)
                        .map_or((*rid, 0.0, false, true), |s| {
                            (*rid, s.level.as_f32(), s.pre_fader, s.enabled)
                        })
                })
                .collect();
            ChannelSnapshot {
                id: tr.id,
                name: tr.name.clone(),
                color: crate::gui::sequencer::track_color_to_egui(tr.color),
                instrument: tr.instrument,
                volume: tr.volume.as_f32(),
                pan: tr.pan.as_f32(),
                mute: tr.mute,
                solo: tr.solo,
                sends,
            }
        })
        .collect();

    let returns = song
        .return_busses()
        .iter()
        .map(|b| ReturnSnapshot {
            id: b.id,
            name: b.name.clone(),
            color: crate::gui::sequencer::track_color_to_egui(b.color),
            volume: b.volume.as_f32(),
            pan: b.pan.as_f32(),
            mute: b.mute,
            solo: b.solo,
            sends: b
                .sends
                .iter()
                .map(|s| (s.target, s.level.as_f32(), s.enabled))
                .collect(),
        })
        .collect();

    Some(MixerSnapshot {
        channels,
        returns,
        return_ids,
    })
}

/// Update and return the smoothed meter level for `key` toward `target`
/// (instant attack, gradual release).
fn smoothed(map: &mut HashMap<u64, f32>, key: u64, target: f32) -> f32 {
    let target = target.clamp(0.0, 1.0);
    let v = map.entry(key).or_insert(0.0);
    *v = if target > *v {
        target
    } else {
        *v * METER_RELEASE
    };
    *v
}

/// Draw a thin vertical post-fader level meter.
fn draw_meter_bar(ui: &mut egui::Ui, level: f32) {
    let t = theme();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(METER_WIDTH, FADER_HEIGHT), egui::Sense::hover());
    // Read-only channel meter: expose the live level to the egui-inspection MCP.
    crate::gui::widgets::expose(
        &response,
        egui::Role::ProgressIndicator,
        "channel meter",
        Some(f64::from(level)),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 1.0, t.colors.bg_dark);
    let h = rect.height() * level.clamp(0.0, 1.0);
    if h > 0.5 {
        let fill = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.bottom() - h),
            rect.right_bottom(),
        );
        painter.rect_filled(fill, 1.0, level_color(level, &t.colors));
    }
}

/// A tall vertical fader. Returns the slider response.
fn vertical_fader(ui: &mut egui::Ui, value: &mut f32) -> egui::Response {
    // For a vertical slider egui uses `slider_width` as the rail length.
    let prev = ui.spacing().slider_width;
    ui.spacing_mut().slider_width = FADER_HEIGHT;
    let resp = ui.add(
        egui::Slider::new(value, 0.0..=1.0)
            .vertical()
            .show_value(false),
    );
    ui.spacing_mut().slider_width = prev;
    resp
}

/// The styled frame shared by every strip — the same rounded, accent-tinted
/// module look as the patch editor (via [`ModuleCard`]). `accent` drives the
/// tint and stroke; `base_fill` is the strip's background tier (track / return
/// / master). Keeps the strip's tight 6 pt inner margin so `center_pad` stays
/// accurate.
fn strip_card(accent: Color32, base_fill: Color32) -> ModuleCard {
    ModuleCard::new(accent)
        .base_fill(base_fill)
        .inner_margin(6.0)
}

/// Leading space to centre `content_width` points of controls within a strip
/// (the `16.0` covers the strip's inner margin plus item spacing).
fn center_pad(content_width: f32) -> f32 {
    ((STRIP_WIDTH - content_width - 16.0) * 0.5).max(0.0)
}

/// Descriptor for an effect type, cached per type. `create_effect` builds (and
/// immediately drops) a full DSP object just to read its descriptor, so caching
/// avoids that allocation on every frame an insert is on screen. Returned as an
/// `Rc` so the per-frame, per-effect lookup is a refcount bump rather than a deep
/// clone of the descriptor's parameter vector. The GUI is single-threaded, so a
/// thread-local cache suffices.
fn cached_descriptor(module_type: ModuleType) -> Option<Rc<synth_core::ModuleDescriptor>> {
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<ModuleType, Rc<synth_core::ModuleDescriptor>>> =
            std::cell::RefCell::new(HashMap::new());
    }
    CACHE.with(|cache| {
        if let Some(d) = cache.borrow().get(&module_type) {
            return Some(Rc::clone(d));
        }
        let (_, descriptor) = crate::module_factory::create_effect(module_type)?;
        let descriptor = Rc::new(descriptor);
        cache
            .borrow_mut()
            .insert(module_type, Rc::clone(&descriptor));
        Some(descriptor)
    })
}

/// Draw one track channel strip; mutations are written straight to the song.
/// Returns true if the user clicked the jump-to-Rack inserts button.
#[allow(clippy::too_many_arguments)]
fn draw_channel_strip(
    ui: &mut egui::Ui,
    ch: &ChannelSnapshot,
    return_ids: &[(ReturnBusId, String)],
    song: &Arc<synth_sequencer::SharedSong>,
    handle: &EngineHandle,
    eng_id: Option<InstrumentId>,
    state: &mut MixerViewState,
    undo: &mut crate::undo::MixerUndo<'_>,
) -> bool {
    use egui_remixicon::icons as ri;

    let t = theme();
    let mut edit_fx = false;
    ui.allocate_ui(egui::vec2(STRIP_WIDTH, 0.0), |ui| {
        ui.set_width(STRIP_WIDTH);
        strip_card(ch.color, t.colors.bg_module).show(ui, |card| {
            // The frame inherits the horizontal_top layout of the strip row, so
            // wrap everything in a vertical layout to stack the header above the
            // controls (and give the column the full strip width).
            card.vertical(|card| {
                // Channel name in the accent-tinted module header, with the
                // mute/solo toggles living in the header bar the same way the
                // patch-module "Active" toggle does.
                card.header(&ch.name, None, false, |ui| {
                    // Emitted right-to-left (see `draw_module_header`), so reverse
                    // reading order: link · solo · mute → renders mute · solo · link.
                    // Inserts live on the instrument and are edited in the Rack; the
                    // external-link icon signals the button jumps to another view
                    // rather than opening an inline editor.
                    if icon_button(
                        ui,
                        ri::EXTERNAL_LINK_LINE,
                        t.colors.text_secondary,
                        "Edit this channel's insert effects in the Rack",
                    )
                    .clicked()
                    {
                        edit_fx = true;
                    }
                    // Solo and mute clear each other, so the resulting state
                    // is read back from the track rather than assumed — undoing
                    // a solo that silently un-muted has to restore both, in one
                    // step.
                    if solo_toggle(ui, ch.solo).clicked()
                        && let Some(tr) = song.write().track_mut(ch.id)
                    {
                        let (was_solo, was_mute) = (tr.solo, tr.mute);
                        tr.toggle_solo();
                        undo.record_click(track_toggle_changes(
                            ch.id,
                            (was_solo, was_mute),
                            (tr.solo, tr.mute),
                        ));
                    }
                    if mute_toggle(ui, ch.mute).clicked()
                        && let Some(tr) = song.write().track_mut(ch.id)
                    {
                        let (was_solo, was_mute) = (tr.solo, tr.mute);
                        tr.toggle_mute();
                        undo.record_click(track_toggle_changes(
                            ch.id,
                            (was_solo, was_mute),
                            (tr.solo, tr.mute),
                        ));
                    }
                });
                let ui = card.body();

                // Sends to each return bus.
                if !return_ids.is_empty() {
                    caption(ui, "Sends", CaptionTone::Secondary);
                    for (rid, rname) in return_ids {
                        let (_, level, pre, enabled) = ch
                            .sends
                            .iter()
                            .find(|(id, _, _, _)| id == rid)
                            .copied()
                            .unwrap_or((*rid, 0.0, false, true));
                        draw_send_row(ui, song, ch.id, *rid, rname, level, pre, enabled, undo);
                    }
                    ui.add_space(t.spacing.xs);
                }

                // Pan.
                let mut pan = ch.pan;
                let pan_response = ui.add(
                    egui::Slider::new(&mut pan, -1.0..=1.0)
                        .show_value(true)
                        .fixed_decimals(2)
                        .text("Pan"),
                );
                if pan_response.changed()
                    && let Some(tr) = song.write().track_mut(ch.id)
                {
                    tr.pan = BipolarValue::new(pan);
                }
                undo.record_drag(
                    &pan_response,
                    MixerValue::Balance(BipolarValue::new(ch.pan)),
                    MixerValue::Balance(BipolarValue::new(pan)),
                    |old, new| UndoAction::SetTrackMixer {
                        track_id: ch.id,
                        param: TrackMixerParam::Pan,
                        old,
                        new,
                    },
                );

                // Level meter + volume fader, side by side.
                let peak = eng_id.map_or(0.0, |id| handle.channel_peak(id));
                let level = eng_id
                    .map(|id| smoothed(&mut state.channel_meter_smooth, id.as_u64(), peak))
                    .unwrap_or(0.0);
                ui.horizontal(|ui| {
                    ui.add_space(center_pad(METER_WIDTH + 24.0));
                    draw_meter_bar(ui, level);
                    let mut vol = ch.volume;
                    let fader = vertical_fader(ui, &mut vol);
                    if fader.changed()
                        && let Some(tr) = song.write().track_mut(ch.id)
                    {
                        tr.volume = NormalizedValue::new(vol);
                    }
                    undo.record_drag(
                        &fader,
                        MixerValue::Level(NormalizedValue::new(ch.volume)),
                        MixerValue::Level(NormalizedValue::new(vol)),
                        |old, new| UndoAction::SetTrackMixer {
                            track_id: ch.id,
                            param: TrackMixerParam::Volume,
                            old,
                            new,
                        },
                    );
                });
                caption(ui, format!("{:.2}", ch.volume), CaptionTone::Secondary);
            });
        });
    });
    edit_fx
}

/// One send row: a level slider plus a pre/post toggle. A level of 0 removes the
/// send entirely; any positive level creates/updates it.
#[allow(clippy::too_many_arguments)]
fn draw_send_row(
    ui: &mut egui::Ui,
    song: &Arc<synth_sequencer::SharedSong>,
    track: TrackId,
    target: ReturnBusId,
    name: &str,
    level: f32,
    pre_fader: bool,
    enabled: bool,
    undo: &mut crate::undo::MixerUndo<'_>,
) {
    let t = theme();
    let active = level > 0.0;
    ui.horizontal(|ui| {
        // Enable / bypass toggle: a non-destructive on/off for an active send
        // (keeps its level & tap point). Only meaningful once a send exists.
        let mut on = enabled;
        if ui
            .add_enabled(active, egui::Checkbox::without_text(&mut on))
            .on_hover_text("Enable / bypass this send")
            .changed()
        {
            let before = current_send(song, track, target);
            set_send_enabled(song, track, target, on);
            push_send_change(undo, song, track, target, before);
        }
        let short: String = name.chars().take(4).collect();
        // Bypassed (active level but disabled) reads in the muted accent so it's
        // visually distinct from a plain inactive/enabled send.
        let label_color = if active && !enabled {
            t.colors.accent_orange
        } else {
            t.colors.text_dim
        };
        caption(ui, short, CaptionTone::Color(label_color)).on_hover_text(name);
        let mut lvl = level;
        let slider = ui
            .add(
                egui::Slider::new(&mut lvl, 0.0..=1.0)
                    .show_value(false)
                    .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.5 }),
            )
            .on_hover_text(format!("Send to {name}"));
        if slider.changed() {
            // The gesture's starting state is captured before the first write,
            // so undoing a drag that crossed zero (which deletes the send)
            // still restores it.
            undo.coalescer.begin(
                slider.id,
                GestureStart::TrackSend(current_send(song, track, target)),
            );
            apply_send(song, track, target, lvl, pre_fader);
        }
        if let Some(GestureStart::TrackSend(before)) = undo.coalescer.end_if_finished(&slider) {
            push_send_change(undo, song, track, target, before);
        }
        // Pre/post toggle (only meaningful when the send is active).
        let pp = if pre_fader { "Pre" } else { "Post" };
        if ui
            .add_enabled(
                active,
                egui::Button::new(
                    RichText::new(pp)
                        .size(t.fonts.size_small)
                        .color(t.colors.text_secondary),
                ),
            )
            .on_hover_text("Toggle pre/post-fader send")
            .clicked()
        {
            let before = current_send(song, track, target);
            apply_send(song, track, target, level, !pre_fader);
            push_send_change(undo, song, track, target, before);
        }
    });
}

/// The track's send to `target` as it stands, or `None` if there is no send.
fn current_send(
    song: &Arc<synth_sequencer::SharedSong>,
    track: TrackId,
    target: ReturnBusId,
) -> Option<TrackSend> {
    song.read()
        .track(track)?
        .sends
        .iter()
        .find(|s| s.target == target)
        .cloned()
}

/// Push one undo entry for a send edit, reading the post-edit state back from
/// the song.
///
/// `None` on either side means "no send": the mixer deletes a send when its
/// level reaches zero, so create, adjust and remove all arrive here.
fn push_send_change(
    undo: &mut crate::undo::MixerUndo<'_>,
    song: &Arc<synth_sequencer::SharedSong>,
    track: TrackId,
    target: ReturnBusId,
    before: Option<TrackSend>,
) {
    let after = current_send(song, track, target);
    if before != after {
        undo.undo.push(UndoAction::SetTrackSend {
            track_id: track,
            return_bus: target,
            old: before,
            new: after,
        });
    }
}

/// Toggle a send's non-destructive enable flag. No-op if the send doesn't exist.
fn set_send_enabled(
    song: &Arc<synth_sequencer::SharedSong>,
    track: TrackId,
    target: ReturnBusId,
    enabled: bool,
) {
    let mut sw = song.write();
    if let Some(tr) = sw.track_mut(track)
        && let Some(send) = tr.sends.iter_mut().find(|s| s.target == target)
    {
        send.enabled = enabled;
    }
}

/// Draw bus-to-bus send rows for a return strip: one per *other* return bus this
/// return can legally feed (no self, no cycle), each with a level slider and an
/// enable toggle. Level 0 removes the send. Cyclic targets are hidden.
fn draw_return_sends(
    ui: &mut egui::Ui,
    song: &Arc<synth_sequencer::SharedSong>,
    rb: &ReturnSnapshot,
    return_ids: &[(ReturnBusId, String)],
    undo: &mut crate::undo::MixerUndo<'_>,
) {
    let t = theme();
    let candidates: Vec<(ReturnBusId, String)> = {
        let s = song.read();
        return_ids
            .iter()
            .filter(|(id, _)| *id != rb.id && !s.return_send_would_cycle(rb.id, *id))
            .cloned()
            .collect()
    };
    if candidates.is_empty() {
        return;
    }
    caption(ui, "Bus sends", CaptionTone::Secondary);
    for (target, tname) in &candidates {
        let (level, enabled) = rb
            .sends
            .iter()
            .find(|(id, _, _)| id == target)
            .map_or((0.0, true), |(_, l, e)| (*l, *e));
        let active = level > 0.0;
        ui.horizontal(|ui| {
            let mut on = enabled;
            if ui
                .add_enabled(active, egui::Checkbox::without_text(&mut on))
                .on_hover_text("Enable / bypass this bus send")
                .changed()
            {
                let before = current_return_send(song, rb.id, *target);
                set_return_send_enabled(song, rb.id, *target, on);
                push_return_send_change(undo, song, rb.id, *target, before);
            }
            let short: String = tname.chars().take(4).collect();
            let color = if active && !enabled {
                t.colors.accent_orange
            } else {
                t.colors.text_dim
            };
            caption(ui, short, CaptionTone::Color(color)).on_hover_text(tname);
            let mut lvl = level;
            let slider = ui
                .add(
                    egui::Slider::new(&mut lvl, 0.0..=1.0)
                        .show_value(false)
                        .handle_shape(egui::style::HandleShape::Rect { aspect_ratio: 0.5 }),
                )
                .on_hover_text(format!("Send to {tname}"));
            if slider.changed() {
                // Capture before the first write of the gesture, so undoing a
                // drag that crossed zero (which deletes the send) restores it.
                undo.coalescer.begin(
                    slider.id,
                    GestureStart::ReturnSend(current_return_send(song, rb.id, *target)),
                );
                apply_return_send(song, rb.id, *target, lvl);
            }
            if let Some(GestureStart::ReturnSend(before)) = undo.coalescer.end_if_finished(&slider)
            {
                push_return_send_change(undo, song, rb.id, *target, before);
            }
        });
    }
}

/// The bus-to-bus send from `from` to `target` as it stands, or `None`.
fn current_return_send(
    song: &Arc<synth_sequencer::SharedSong>,
    from: ReturnBusId,
    target: ReturnBusId,
) -> Option<synth_sequencer::ReturnSend> {
    song.read()
        .return_busses()
        .iter()
        .find(|b| b.id == from)?
        .sends
        .iter()
        .find(|s| s.target == target)
        .copied()
}

/// Push one undo entry for a bus-to-bus send edit, reading the post-edit state
/// back from the song. Mirrors [`push_send_change`] for the track-send path.
fn push_return_send_change(
    undo: &mut crate::undo::MixerUndo<'_>,
    song: &Arc<synth_sequencer::SharedSong>,
    from: ReturnBusId,
    target: ReturnBusId,
    before: Option<synth_sequencer::ReturnSend>,
) {
    let after = current_return_send(song, from, target);
    if before != after {
        undo.undo.push(UndoAction::SetReturnSend {
            from,
            target,
            old: before,
            new: after,
        });
    }
}

/// Write a bus-to-bus send to the song: level 0 removes it, positive level
/// upserts it. Guards against cycles even though the UI hides cyclic targets.
fn apply_return_send(
    song: &Arc<synth_sequencer::SharedSong>,
    from: ReturnBusId,
    target: ReturnBusId,
    level: f32,
) {
    let mut sw = song.write();
    if level <= 0.0 {
        if let Some(bus) = sw.return_bus_mut(from) {
            bus.sends.retain(|s| s.target != target);
        }
        return;
    }
    if sw.return_send_would_cycle(from, target) {
        return;
    }
    if let Some(bus) = sw.return_bus_mut(from) {
        if let Some(send) = bus.sends.iter_mut().find(|s| s.target == target) {
            send.level = NormalizedValue::new(level);
        } else {
            bus.sends.push(synth_sequencer::ReturnSend {
                target,
                level: NormalizedValue::new(level),
                enabled: true,
            });
        }
    }
}

/// Toggle a bus-to-bus send's enable flag. No-op if the send doesn't exist.
fn set_return_send_enabled(
    song: &Arc<synth_sequencer::SharedSong>,
    from: ReturnBusId,
    target: ReturnBusId,
    enabled: bool,
) {
    let mut sw = song.write();
    if let Some(bus) = sw.return_bus_mut(from)
        && let Some(send) = bus.sends.iter_mut().find(|s| s.target == target)
    {
        send.enabled = enabled;
    }
}

/// Write a send to the song: level 0 removes it, positive level upserts it.
fn apply_send(
    song: &Arc<synth_sequencer::SharedSong>,
    track: TrackId,
    target: ReturnBusId,
    level: f32,
    pre_fader: bool,
) {
    let mut sw = song.write();
    let Some(tr) = sw.track_mut(track) else {
        return;
    };
    if level <= 0.0 {
        tr.sends.retain(|s| s.target != target);
    } else if let Some(send) = tr.sends.iter_mut().find(|s| s.target == target) {
        send.level = NormalizedValue::new(level);
        send.pre_fader = pre_fader;
    } else {
        tr.sends.push(TrackSend {
            target,
            level: NormalizedValue::new(level),
            pre_fader,
            enabled: true,
        });
    }
}

/// The undo entries for one click on a track's mute or solo button.
///
/// Both are reported because the two clear each other: soloing a track also
/// un-mutes it, and undoing has to put both back. `before`/`after` are
/// `(solo, mute)` read either side of the toggle.
fn track_toggle_changes(
    track_id: TrackId,
    before: (bool, bool),
    after: (bool, bool),
) -> Vec<UndoAction> {
    [
        (TrackMixerParam::Solo, before.0, after.0),
        (TrackMixerParam::Mute, before.1, after.1),
    ]
    .into_iter()
    .filter_map(|(param, was, now)| {
        crate::undo::toggle_change(was, now, |old, new| UndoAction::SetTrackMixer {
            track_id,
            param,
            old,
            new,
        })
    })
    .collect()
}

/// The return-bus twin of [`track_toggle_changes`].
fn return_toggle_changes(
    bus_id: ReturnBusId,
    before: (bool, bool),
    after: (bool, bool),
) -> Vec<UndoAction> {
    [
        (TrackMixerParam::Solo, before.0, after.0),
        (TrackMixerParam::Mute, before.1, after.1),
    ]
    .into_iter()
    .filter_map(|(param, was, now)| {
        crate::undo::toggle_change(was, now, |old, new| UndoAction::SetReturnBusMixer {
            bus_id,
            param,
            old,
            new,
        })
    })
    .collect()
}

/// Draw a return-bus strip. Returns true if the user asked to delete it.
#[allow(clippy::too_many_arguments)]
fn draw_return_strip(
    ui: &mut egui::Ui,
    rb: &ReturnSnapshot,
    song: &Arc<synth_sequencer::SharedSong>,
    handle: &mut EngineHandle,
    effects: &[EffectInfo],
    return_ids: &[(ReturnBusId, String)],
    state: &mut MixerViewState,
    undo: &mut crate::undo::MixerUndo<'_>,
) -> bool {
    use egui_remixicon::icons as ri;

    let t = theme();
    let mut delete = false;
    // The column is as wide as its insert modules, but collapses to the plain
    // strip width when the bus has no inserts so empty returns don't leave a
    // wide blank gap. The strip itself always keeps the standard strip width and
    // sits left-aligned at the top.
    let col_width = if effects.is_empty() {
        STRIP_WIDTH
    } else {
        INSERT_WIDTH
    };
    ui.allocate_ui(egui::vec2(col_width, 0.0), |ui| {
        ui.set_width(col_width);
        // The strip row is laid out left-to-right, so wrap the strip and its
        // insert modules in a vertical column: the strip on top, then each
        // effect stacked below it (the way the Rack stacks an effect chain) so
        // the chain is always visible without a popup.
        ui.vertical(|ui| {
            ui.allocate_ui(egui::vec2(STRIP_WIDTH, 0.0), |ui| {
                ui.set_width(STRIP_WIDTH);
                strip_card(t.colors.accent_green, t.colors.bg_panel).show(ui, |card| {
                    // The frame inherits the horizontal_top layout of the strip row, so
                    // wrap everything in a vertical layout to stack the header above the
                    // controls (and give the column the full strip width).
                    card.vertical(|card| {
                        // Name — click the header to rename inline.
                        let editing = state
                            .editing_return_name
                            .as_ref()
                            .is_some_and(|(id, _)| *id == rb.id);
                        if editing {
                            if let Some((_, buf)) = state.editing_return_name.as_mut() {
                                let resp = card.body().add(
                                    egui::TextEdit::singleline(buf)
                                        .desired_width(STRIP_WIDTH - 16.0)
                                        .hint_text("Name"),
                                );
                                if resp.lost_focus() {
                                    let new_name = buf.clone();
                                    if let Some(bus) = song.write().return_bus_mut(rb.id) {
                                        bus.name = new_name;
                                    }
                                    state.editing_return_name = None;
                                } else {
                                    resp.request_focus();
                                }
                            }
                        } else {
                            let resp = card.header_with_accent(
                                rb.color,
                                &format!("{} {}", ri::CORNER_DOWN_LEFT_LINE, rb.name),
                                Some("Click to rename".to_owned()),
                                true,
                                |ui| {
                                    // Emitted right-to-left (see `draw_module_header`),
                                    // so reverse reading order: close · solo · mute →
                                    // renders mute · solo · close, mirroring the patch
                                    // module header.
                                    if icon_button(
                                        ui,
                                        ri::CLOSE_LINE,
                                        t.colors.text_dim,
                                        "Delete return bus",
                                    )
                                    .clicked()
                                    {
                                        delete = true;
                                    }
                                    // `set_solo`/`set_mute` clear each other, so
                                    // both are read back and recorded as one
                                    // undo step.
                                    if solo_toggle(ui, rb.solo).clicked()
                                        && let Some(bus) = song.write().return_bus_mut(rb.id)
                                    {
                                        let before = (bus.solo, bus.mute);
                                        bus.set_solo(!bus.solo);
                                        undo.record_click(return_toggle_changes(
                                            rb.id,
                                            before,
                                            (bus.solo, bus.mute),
                                        ));
                                    }
                                    if mute_toggle(ui, rb.mute).clicked()
                                        && let Some(bus) = song.write().return_bus_mut(rb.id)
                                    {
                                        let before = (bus.solo, bus.mute);
                                        bus.set_mute(!bus.mute);
                                        undo.record_click(return_toggle_changes(
                                            rb.id,
                                            before,
                                            (bus.solo, bus.mute),
                                        ));
                                    }
                                },
                            );
                            if resp.clicked() {
                                state.editing_return_name = Some((rb.id, rb.name.clone()));
                            }
                        }
                        let ui = card.body();

                        ui.add_space(t.spacing.xs);

                        // Pan.
                        let mut pan = rb.pan;
                        let pan_response = ui.add(
                            egui::Slider::new(&mut pan, -1.0..=1.0)
                                .show_value(true)
                                .fixed_decimals(2)
                                .text("Pan"),
                        );
                        if pan_response.changed()
                            && let Some(bus) = song.write().return_bus_mut(rb.id)
                        {
                            bus.pan = BipolarValue::new(pan);
                        }
                        undo.record_drag(
                            &pan_response,
                            MixerValue::Balance(BipolarValue::new(rb.pan)),
                            MixerValue::Balance(BipolarValue::new(pan)),
                            |old, new| UndoAction::SetReturnBusMixer {
                                bus_id: rb.id,
                                param: TrackMixerParam::Pan,
                                old,
                                new,
                            },
                        );

                        // Bus-to-bus sends: route this return into other returns
                        // (acyclic only). Each candidate target gets a level slider
                        // + enable toggle; cyclic targets are hidden.
                        draw_return_sends(ui, song, rb, return_ids, undo);

                        // Level meter + volume fader.
                        let level = smoothed(
                            &mut state.return_meter_smooth,
                            u64::from(rb.id.0),
                            handle.return_peak(rb.id),
                        );
                        ui.horizontal(|ui| {
                            ui.add_space(center_pad(METER_WIDTH + 24.0));
                            draw_meter_bar(ui, level);
                            let mut vol = rb.volume;
                            let fader = vertical_fader(ui, &mut vol);
                            if fader.changed()
                                && let Some(bus) = song.write().return_bus_mut(rb.id)
                            {
                                bus.volume = NormalizedValue::new(vol);
                            }
                            undo.record_drag(
                                &fader,
                                MixerValue::Level(NormalizedValue::new(rb.volume)),
                                MixerValue::Level(NormalizedValue::new(vol)),
                                |old, new| UndoAction::SetReturnBusMixer {
                                    bus_id: rb.id,
                                    param: TrackMixerParam::Volume,
                                    old,
                                    new,
                                },
                            );
                        });
                        caption(ui, format!("{:.2}", rb.volume), CaptionTone::Secondary);
                    });
                });
            });

            // Insert effects (Rack-width modules), stacked vertically beneath the
            // strip the way the Rack stacks an effect chain. A compact menu
            // appends a new effect.
            for fx in effects {
                ui.add_space(t.spacing.xs);
                draw_effect_module(ui, EffectChain::Return(rb.id), fx, effects, handle, undo);
            }
            ui.add_space(t.spacing.xs);
            ui.menu_button(
                RichText::new("+ Add FX")
                    .size(t.fonts.size_small)
                    .color(t.colors.accent_green),
                |ui| {
                    for &mt in RETURN_FX {
                        if ui.button(mt.name()).clicked() {
                            add_effect(handle, EffectChain::Return(rb.id), mt, effects, undo);
                            ui.close();
                        }
                    }
                },
            );
        });
    });
    delete
}

/// Draw one return-bus effect as a Rack-style module box: the shared
/// [`ModuleCard`] tinted by the effect's category, with a standard header
/// carrying the bypass toggle and remove button, then the shared descriptor-
/// driven parameter grid (knobs/sliders/dropdowns/toggles — identical to the
/// patch editor). Bypassed effects are dimmed. Stacked vertically beneath the
/// return strip by the caller so the inserts read like a patch-module chain.
fn draw_effect_module(
    ui: &mut egui::Ui,
    target: EffectChain,
    fx: &EffectInfo,
    chain: &[EffectInfo],
    handle: &mut EngineHandle,
    undo: &mut crate::undo::MixerUndo<'_>,
) {
    use egui_remixicon::icons as ri;
    let t = theme();
    let descriptor = cached_descriptor(fx.module_type);
    let accent = descriptor
        .as_ref()
        .map_or(t.colors.accent_cyan, |d| category_color(d.category));
    let card = ModuleCard::new(accent)
        .opacity(if fx.bypassed { 0.55 } else { 1.0 })
        .inner_margin(6.0)
        .module_width(synth_core::ModuleWidth::Medium);
    card.show(ui, |card| {
        // A unique id scope per effect so two inserts of the same type on a bus
        // (and the same type across busses / master) don't collide on widget ids.
        card.push_id((target.id_seed(), fx.module_id), |card| {
            card.vertical(|card| {
                card.header(fx.module_type.name(), None, false, |ui| {
                    // Emitted right-to-left (see `draw_module_header`), so reverse
                    // reading order: close · power → renders power · close, matching
                    // the patch module header (same power/bypass button, no checkbox).
                    if icon_button(ui, ri::CLOSE_LINE, t.colors.text_dim, "Remove effect").clicked()
                    {
                        // Captured before removing (the instance cannot be
                        // stored, so undo rebuilds from type and settings), but
                        // only recorded once the engine has accepted the
                        // removal — a rejected command means nothing happened,
                        // and an undo entry for it would re-add a second copy.
                        let snapshot = snapshot_of(fx, chain);
                        if handle.send(target.remove(fx.module_id)) {
                            undo.undo.push(UndoAction::SetChainEffect {
                                chain: target,
                                old: Some(Box::new(snapshot)),
                                new: None,
                            });
                        }
                    }
                    if bypass_toggle(ui, fx.bypassed).clicked() {
                        // Toggle: the new enabled state is the opposite of the
                        // current (active) one, i.e. the current bypassed flag.
                        if handle.send(target.set_enabled(fx.module_id, fx.bypassed)) {
                            undo.undo.push(UndoAction::SetChainEffectBypass {
                                chain: target,
                                module_id: fx.module_id,
                                old: fx.bypassed,
                                new: !fx.bypassed,
                            });
                        }
                    }
                });

                // Parameter widgets rendered by the shared, descriptor-driven
                // grid (knobs, sliders, dropdowns, toggles) — the same code the
                // Rack uses. Values come from the engine snapshot; every choice
                // is shown (no mod-matrix filtering on an effect).
                if let Some(descriptor) = descriptor.as_deref() {
                    let changes = crate::gui::widgets::draw_parameter_grid(
                        card.body(),
                        descriptor,
                        accent,
                        |p| {
                            fx.params
                                .iter()
                                .find(|pp| pp.same_kind(&p.id))
                                .map_or(p.range.default, Param::as_f32)
                        },
                        |_, _| true,
                        // Effects have no modulation markers in the mixer view.
                        |_| crate::gui::widgets::ModMarkers::default(),
                    );
                    for (param, value) in changes {
                        let new = param.id.with_f32(value);
                        let old = fx
                            .params
                            .iter()
                            .find(|p| p.same_kind(&new))
                            .copied()
                            .unwrap_or(param.id);
                        if old != new {
                            undo.undo.push(UndoAction::SetChainEffectParameter {
                                chain: target,
                                module_id: fx.module_id,
                                old,
                                new,
                            });
                        }
                        handle.send(target.set_param(fx.module_id, new));
                    }
                }
            });
        });
    });
}

/// Capture an effect's persisted state so undo can rebuild it.
///
/// `chain` is the whole chain it belongs to, in processing order, so restoring
/// can put it back in the slot it held instead of appending it at the end.
fn snapshot_of(fx: &EffectInfo, chain: &[EffectInfo]) -> EffectSnapshot {
    EffectSnapshot {
        chain_order: chain.iter().map(|e| e.module_id).collect(),
        module_id: fx.module_id,
        module_type: fx.module_type,
        params: fx.params.clone(),
        bypassed: fx.bypassed,
    }
}

/// Create and append a new effect to a return-bus or master chain. The fresh
/// `ModuleId` instance is one past the highest existing instance of that type.
fn add_effect(
    handle: &mut EngineHandle,
    target: EffectChain,
    module_type: ModuleType,
    effects: &[EffectInfo],
    undo: &mut crate::undo::MixerUndo<'_>,
) {
    let Some((effect, _descriptor)) = crate::module_factory::create_effect(module_type) else {
        return;
    };
    let instance = effects
        .iter()
        .filter(|fx| fx.module_type == module_type)
        .map(|fx| fx.module_id.instance)
        .max()
        .map_or(1, |m| m.saturating_add(1));
    let module_id = ModuleId::new(module_type, instance);
    if !handle.send(target.add(module_id, effect)) {
        // The engine never got the effect, so there is nothing to undo — an
        // entry here would let Ctrl+Z remove an effect the user still sees.
        return;
    }
    // A fresh effect carries the descriptor's defaults, which the engine
    // applies on construction; recording an empty parameter list is enough for
    // undo, because undoing an addition only has to remove it again.
    undo.undo.push(UndoAction::SetChainEffect {
        chain: target,
        old: None,
        new: Some(Box::new(EffectSnapshot {
            // A new effect is appended, so its position needs no restoring;
            // undoing an addition only has to remove it again.
            chain_order: Vec::new(),
            module_id,
            module_type,
            params: Vec::new(),
            bypassed: false,
        })),
    });
}

/// Draw the master strip with its insert-effect chain. Master volume is
/// engine-owned (atomic + command); the master effects are an engine-side chain
/// (`instrument_id: None`), edited inline here like the return inserts.
fn draw_master_strip(
    ui: &mut egui::Ui,
    handle: &mut EngineHandle,
    effects: &[EffectInfo],
    undo: &mut crate::undo::MixerUndo<'_>,
) {
    let t = theme();
    let master = handle.state.master_volume.load();
    let (peak_l, peak_r) = handle.peak_meters();
    let level = peak_l.as_f32().max(peak_r.as_f32());
    ui.vertical(|ui| {
        ui.allocate_ui(egui::vec2(STRIP_WIDTH, 0.0), |ui| {
            ui.set_width(STRIP_WIDTH);
            strip_card(t.colors.accent_primary, t.colors.bg_widget).show(ui, |card| {
                card.vertical(|card| {
                    card.header("Master", None, false, |_| {});
                    let ui = card.body();
                    ui.add_space(t.spacing.xs);

                    ui.horizontal(|ui| {
                        ui.add_space(center_pad(METER_WIDTH + 24.0));
                        draw_meter_bar(ui, level);
                        let mut vol = master;
                        let fader = vertical_fader(ui, &mut vol);
                        if fader.changed() {
                            handle.send(EngineCommand::SetMasterVolume(Gain::new(vol)));
                        }
                        undo.record_drag(
                            &fader,
                            MixerValue::Level(NormalizedValue::new(master)),
                            MixerValue::Level(NormalizedValue::new(vol)),
                            |old, new| UndoAction::SetMasterVolume { old, new },
                        );
                    });
                    caption(ui, format!("{master:.2}"), CaptionTone::Secondary);
                });
            });
        });

        // Master insert effects (final chain applied to the full mix), stacked
        // beneath the fader like the return inserts.
        for fx in effects {
            ui.add_space(t.spacing.xs);
            draw_effect_module(ui, EffectChain::Master, fx, effects, handle, undo);
        }
        ui.add_space(t.spacing.xs);
        ui.menu_button(
            RichText::new("+ Add FX")
                .size(t.fonts.size_small)
                .color(t.colors.accent_green),
            |ui| {
                for &mt in RETURN_FX {
                    if ui.button(mt.name()).clicked() {
                        add_effect(handle, EffectChain::Master, mt, effects, undo);
                        ui.close();
                    }
                }
            },
        );
    });
}

/// Apply a deferred return-bus add/remove (song write + engine channel command).
fn apply_mutation(
    mutation: MixerMutation,
    handle: &mut EngineHandle,
    song: &Arc<synth_sequencer::SharedSong>,
    undo: &mut crate::undo::MixerUndo<'_>,
) {
    match mutation {
        MixerMutation::CreateReturn => {
            let name = {
                let n = song.read().return_busses().len() + 1;
                format!("Return {n}")
            };
            let id = song.write().create_return_bus(name);
            if handle.send(EngineCommand::CreateReturnBus { id }) {
                let created = {
                    let sr = song.read();
                    sr.return_bus_index(id)
                        .and_then(|index| sr.return_busses().get(index).map(|b| (index, b.clone())))
                };
                if let Some((index, bus)) = created {
                    undo.undo.push(UndoAction::SetReturnBus {
                        // A brand-new bus has no inserts yet.
                        effects: Vec::new(),
                        bus_id: id,
                        index,
                        old: None,
                        new: Some(Box::new(bus)),
                    });
                }
            } else {
                // Roll back so song and engine agree on the return-bus set.
                // Nothing happened from the user's point of view, so nothing
                // goes on the undo stack either.
                let mut song_w = song.write();
                song_w.delete_return_bus(id);
                handle.state.shared_graph.invalidate_identity_lineage();
            }
        }
        MixerMutation::DeleteReturn(id) => {
            // Capture the bus *and its position* before deleting: undo has to
            // restore its name, colour, fader and bus-to-bus sends, in the strip
            // slot it occupied — not an empty bus appended to the end.
            // The insert chain lives in the engine, not the song, and goes
            // down with the bus — capture it too or undo brings the bus back
            // bare.
            let effects: Vec<EffectSnapshot> = handle
                .state
                .return_bus_effects
                .read()
                .iter()
                .find(|bus| bus.id == id)
                .map(|bus| {
                    // Rebuilt in chain order, so each `add` appends into the
                    // right slot and no explicit reorder is needed.
                    bus.effects
                        .iter()
                        .map(|e| EffectSnapshot {
                            chain_order: Vec::new(),
                            module_id: e.module_id,
                            module_type: e.module_type,
                            params: e.parameters.clone(),
                            bypassed: e.bypassed,
                        })
                        .collect()
                })
                .unwrap_or_default();
            let removed = {
                let mut sw = song.write();
                let index = sw.return_bus_index(id);
                let removed = index.zip(sw.delete_return_bus(id));
                if removed.is_some() {
                    // Song owns bus IDs; queue refusal cannot preserve continuity.
                    handle.state.shared_graph.invalidate_identity_lineage();
                }
                removed
            };
            if let Some((index, bus)) = removed {
                handle.send(EngineCommand::RemoveReturnBus { id });
                undo.undo.push(UndoAction::SetReturnBus {
                    effects,
                    bus_id: id,
                    index,
                    old: Some(Box::new(bus)),
                    new: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::STRIP_WIDTH;
    use crate::gui::widgets::draw_module_header;
    use eframe::egui;

    /// Measure the `available_width` of a strip's content column, reproducing the
    /// real layout nesting: the strip row is `horizontal_top`, so the frame
    /// inherits a horizontal layout. `wrapped` mirrors the strips, putting the
    /// header and column inside one `ui.vertical`; the unwrapped variant draws
    /// the header directly in the (horizontal) frame, which leaves the sibling
    /// column with ~zero width — the bug the wrapping fixes.
    fn column_available_width(wrapped: bool) -> f32 {
        let ctx = egui::Context::default();
        let mut avail = f32::NAN;
        // Two passes: the first lays out fonts/sizing, the second is stable.
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), |ui| {
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui(egui::vec2(STRIP_WIDTH, 0.0), |ui| {
                            ui.set_width(STRIP_WIDTH);
                            egui::Frame::new().inner_margin(6.0).show(ui, |ui| {
                                let mut body = |ui: &mut egui::Ui| {
                                    draw_module_header(
                                        ui,
                                        super::CLIP_WARN_ORANGE,
                                        "V1 pulse",
                                        None,
                                        false,
                                        |_| {},
                                    );
                                    avail = ui.available_width();
                                };
                                if wrapped {
                                    ui.vertical(body);
                                } else {
                                    body(ui);
                                }
                            });
                        });
                    });
                });
            })
            .textures_delta
            .clear();
        }
        avail
    }

    /// Regression guard for the channel-strip layout: drawing the module header
    /// directly in the (horizontal) frame leaves the content column with ~zero
    /// width; wrapping header + content in one `ui.vertical` stacks them and
    /// restores the full strip content width.
    #[test]
    fn wrapping_in_a_vertical_layout_stacks_header_and_content() {
        let unwrapped = column_available_width(false);
        let wrapped = column_available_width(true);
        assert!(
            unwrapped < 1.0,
            "header drawn in the horizontal frame collapses the column: got {unwrapped}"
        );
        assert!(
            wrapped > STRIP_WIDTH - 16.0,
            "wrapping in a vertical layout keeps ~the full strip width: got {wrapped}"
        );
    }
}

#[cfg(test)]
mod lineage_tests {
    use super::*;

    #[test]
    fn deleting_a_song_bus_fences_identity_even_when_the_engine_queue_is_full() {
        let (_engine, mut handle) = synth_engine::SynthEngine::with_command_capacity(
            synth_engine::CommandCapacity::new(1).unwrap(),
        );
        assert!(handle.send(EngineCommand::SetMasterVolume(synth_core::Gain::UNITY)));
        let song = Arc::new(synth_sequencer::SharedSong::new(
            synth_sequencer::Song::new("lineage"),
        ));
        let bus = song.write().create_return_bus("return");
        let lineage = handle.state.shared_graph.identity_lineage();
        let mut undo = crate::undo::UndoManager::default();
        let mut coalescer = crate::undo::DragCoalescer::default();
        let mut mixer_undo = crate::undo::MixerUndo {
            undo: &mut undo,
            coalescer: &mut coalescer,
        };
        apply_mutation(
            MixerMutation::DeleteReturn(bus),
            &mut handle,
            &song,
            &mut mixer_undo,
        );
        assert!(song.read().return_busses().is_empty());
        assert_ne!(handle.state.shared_graph.identity_lineage(), lineage);
    }
}
