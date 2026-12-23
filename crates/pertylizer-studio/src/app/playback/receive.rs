//! Handles reports from the playback worker.
use super::*;

impl State {
    pub(super) fn receive(&self, report: Report) -> Result<(), RuntimeError> {
        let press = &report.press;
        if !self
            .current
            .borrow()
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, press))
            || press.stopped()
        {
            return Ok(());
        }
        if matches!(press.source, Source::Sample(_) | Source::Capture(_)) {
            let message = match report.event {
                Event::Finished => format!("Finished {}", press.source.label()),
                Event::Failed(reason) => {
                    format!("Cannot preview {} · {reason}", press.source.label())
                }
                _ => return Ok(()),
            };
            self.current.take();
            self.end_controls()?;
            return self.status.set(press.diagnostic(message));
        }
        if let Event::PatternPosition(id, at) = report.event {
            self.surface_live_underrun(press)?;
            return self.loop_at.set(Some((id, at)));
        }
        if let Event::Position(at, peaks) = report.event {
            self.peaks.set(peaks)?;
            self.surface_live_underrun(press)?;
            return self.position.set(Some(at));
        }
        if let Event::Underrun(underrun) = report.event {
            return self.record_live_underrun(underrun, true);
        }
        if matches!(report.event, Event::Applied) {
            // Take the single-slot UI receipt before reading the committed watermark so a
            // concurrent commit confirmed before take_receipt() is always observed here, and any
            // commit confirmed after take_receipt() triggers a fresh Event::Applied wake-up.
            let receipt = press
                .controls
                .take_receipt()
                .map_err(pert_ui::ApplicationError::new)?;
            let committed_id = press.controls.last_committed();
            let mut newest_confirmed = None;
            {
                let mut pending = self.pending_committed.borrow_mut();
                while pending.front().is_some_and(|(id, _)| *id <= committed_id) {
                    if let Some((_, snap)) = pending.pop_front() {
                        newest_confirmed = Some(snap);
                    }
                }
            }
            if let Some(confirmed) = newest_confirmed {
                self.running_snapshot.replace(Some(confirmed));
            }
            if let Some(publication) = receipt
                && self
                    .waiting
                    .get()
                    .is_some_and(|(id, _)| id == publication.id)
            {
                self.waiting.set(None);
                self.live
                    .set(live_edit::format_applied(&publication.edit))?;
            }
            let dismissed_id = press.controls.last_dismissed();
            if self.waiting.get().is_some_and(|(id, phase)| {
                phase != live_edit::Phase::Committed && id <= dismissed_id
            }) {
                self.waiting.set(None);
            }
            return Ok(());
        }
        let route = if press.output.is_some() {
            "Audio output"
        } else {
            "No audio output"
        };
        let Some((instrument, _)) = press.source.patch() else {
            let message = match report.event {
                Event::ArrangementPrepared(rate, targets, warning) => {
                    self.apply_prepared_targets(press, rate, targets)?;
                    self.warning.set(warning.unwrap_or_default())?;
                    return self.status.set(format!(
                        "Playing arrangement · {route} · {} Hz",
                        rate.as_u32()
                    ));
                }
                Event::ArrangementUpdated(installed_snapshot, targets, warning) => {
                    let latest_doc = self.snapshot.borrow().clone();
                    let synced_revision = if sounds_the_same(&installed_snapshot, &latest_doc) {
                        if let Source::Arrangement { updates, .. } = &press.source {
                            updates.advance_synced_ordinal(latest_doc.revision());
                        }
                        latest_doc.revision()
                    } else {
                        installed_snapshot.revision()
                    };
                    self.arrangement_synced_ordinal
                        .set(synced_revision.ordinal().as_u64());
                    let nyquist = self.rate.get().as_f32() / 2.0;
                    self.drafts.borrow_mut().retain(|target, draft| {
                        if !targets.contains(target) {
                            return false;
                        }
                        let baseline = live_edit::read_target_value(&installed_snapshot, target)
                            .filter(|val| target.cutoff_node().is_none() || val.as_f32() < nyquist);
                        match baseline {
                            Some(val) => {
                                draft.restore_value = Some(val);
                                true
                            }
                            None => false,
                        }
                    });
                    self.running_snapshot.replace(Some(installed_snapshot));
                    self.pending_committed.borrow_mut().clear();
                    self.rejected
                        .borrow_mut()
                        .retain(|target, _| targets.contains(target));
                    self.show_rejections()?;
                    self.available.replace(Some(targets));
                    self.warning.set(warning.unwrap_or_default())?;
                    if self
                        .waiting
                        .get()
                        .is_some_and(|(_, phase)| phase == live_edit::Phase::Committed)
                    {
                        self.waiting.set(None);
                    }
                    let has_newer = matches!(
                        &press.source,
                        Source::Arrangement { updates, .. } if updates.has_newer(synced_revision)
                    );
                    if !has_newer {
                        self.live.set(format!(
                            "Arrangement · revision {}",
                            synced_revision.ordinal().as_u64()
                        ))?;
                    }
                    return Ok(());
                }
                Event::ArrangementLiveRejected(_rejected_revision) => {
                    // A committed edit was rejected by the live lane (e.g. out-of-domain value or
                    // target dropped concurrently). Desynchronize and fall back to full compilation
                    // of the latest snapshot so playback never silently diverges from the project.
                    self.arrangement_synced_ordinal.set(0);
                    self.pending_committed.borrow_mut().clear();
                    if self
                        .waiting
                        .get()
                        .is_some_and(|(_, phase)| phase == live_edit::Phase::Committed)
                    {
                        self.waiting.set(None);
                    }
                    let latest = self.snapshot.borrow().clone();
                    if let Source::Arrangement { updates, .. } = &press.source
                        && arrangement_refusal(latest.document().data()).is_none()
                        && super::super::arrangement::regular_meter(&latest)
                    {
                        if let Err(reason) = updates.push(latest) {
                            return self.warning.set(format!("Edit pending · {reason}"));
                        }
                        return self.live.set("Updating arrangement".into());
                    }
                    return self
                        .warning
                        .set("Edit pending · Live parameter update rejected".into());
                }
                Event::ArrangementWarning(reason) => {
                    eprintln!("[studio] arrangement warning: {reason}");
                    self.live.set(String::new())?;
                    return self.warning.set(reason);
                }
                Event::Finished => "Arrangement finished".to_owned(),
                Event::Failed(reason) => {
                    eprintln!("[studio] arrangement playback failed: {reason}");
                    format!("Cannot play arrangement · {reason}")
                }
                _ => return Ok(()),
            };
            self.current.take();
            self.end_controls()?;
            return self.status.set(press.diagnostic(message));
        };
        let note = press.source.label();
        let id = instrument.as_u64();
        let text = match report.event {
            Event::ArrangementPrepared(..)
            | Event::ArrangementUpdated(..)
            | Event::ArrangementLiveRejected(_)
            | Event::ArrangementWarning(_)
            | Event::Underrun(_)
            | Event::Applied
            | Event::Position(..)
            | Event::PatternPosition(..) => return Ok(()),
            Event::Bar(revision, warning) => {
                let Source::Pattern(_, _, sequence) = &press.source else {
                    return Ok(());
                };
                if sequence
                    .pending(revision)
                    .map_err(pert_ui::ApplicationError::new)?
                {
                    if let Some(message) = warning {
                        self.warning.set(message)?;
                    }
                    return Ok(());
                }
                self.warning.set(warning.unwrap_or_default())?;
                return self.live.set(format!(
                    "Loop · {note} · revision {}",
                    revision.ordinal().as_u64()
                ));
            }
            Event::Prepared(rate, targets, warning) => {
                self.apply_prepared_targets(press, rate, targets)?;
                return self.warning.set(warning.unwrap_or_default());
            }
            Event::Rendering(voices, rate) if !press.released() => {
                let route = rate.map_or_else(
                    || route.to_owned(),
                    |rate| format!("Audio · {} Hz", rate.as_u32()),
                );
                format!(
                    "Rendering {note} · Instrument {id} · {} voices · {route}",
                    voices.get()
                )
            }
            Event::Silent if !press.released() => {
                format!("No signal yet · {note} · Instrument {id}")
            }
            Event::Rendering(..) | Event::Silent => return Ok(()),
            Event::Finished => {
                self.current.take();
                self.end_controls()?;
                return self.status.set(press.diagnostic(self.status.get()?));
            }
            Event::TailLimit => {
                self.current.take();
                self.end_controls()?;
                press.diagnostic(format!(
                    "Released {note} · Preview tail stopped after 30 seconds"
                ))
            }
            Event::Released(signal) => {
                self.settled.set(true);
                if signal {
                    format!("Released {note} · Instrument {id} · {route}")
                } else {
                    format!("Released {note} · No signal before release")
                }
            }
            Event::Failed(reason) => {
                eprintln!("[studio] preview failed ({note} · Instrument {id}): {reason}");
                self.current.take();
                self.waiting.set(None);
                self.end_controls()?;
                if press.latch && !press.released() {
                    self.hold.set(false)?;
                }
                press.diagnostic(format!(
                    "Cannot preview {note} · Instrument {id} · {reason}"
                ))
            }
        };
        self.status.set(text)
    }
}
