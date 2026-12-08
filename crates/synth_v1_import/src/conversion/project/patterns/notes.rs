use super::values::Wire;
use super::*;
use synth_project_v2::{
    editor::VoiceLaneIndex,
    notes::*,
    values::{LinearGain, ModulationRate, NoteTime, PitchOffset},
};

impl State {
    fn glide(
        &mut self,
        record: &ProjectSourceRecord,
        destination: &str,
    ) -> Result<Option<NoteGlide>, ProjectPatternsError> {
        let before = self.repairs;
        let Some(glide) = self.block(record, "glide", ProjectRecordKind::NoteGlide)? else {
            self.absent_block(record, "glide", destination.into())?;
            return Ok(None);
        };
        #[derive(serde::Deserialize)]
        enum From {
            Semitones(Box<serde_json::value::RawValue>),
            Pitch(Box<serde_json::value::RawValue>),
        }
        let from = glide
            .field("from")?
            .and_then(|field| serde_json::from_str::<From>(field.raw()).ok());
        let Some(from) = from else {
            self.reject_field(record, "glide")?;
            self.unknown(&glide);
            self.transfer(
                record,
                "glide",
                destination.into(),
                Some(Normalization::NativeAbsence),
            )?;
            return Ok(None);
        };
        let from_record = self
            .block(&glide, "from", ProjectRecordKind::NoteGlideFrom)?
            .ok_or(ProjectPatternsError::Context)?;
        let from = match from {
            From::Semitones(raw) => {
                // The raw payload is decoded from the actual enum; field selection
                // below still uses its immutable source coordinate.
                let _payload = raw;
                GlideFrom::Semitones(self.value::<PitchOffset>(
                    &from_record,
                    "Semitones",
                    format!("{destination}/from/semitones"),
                    "0.0",
                    false,
                    Wire::Float,
                )?)
            }
            From::Pitch(raw) => {
                let Ok(pitch) = serde_json::from_str::<synth_core::MidiNote>(raw.get()) else {
                    self.reject_field(record, "glide")?;
                    self.unknown(&glide);
                    self.transfer(
                        record,
                        "glide",
                        destination.into(),
                        Some(Normalization::NativeAbsence),
                    )?;
                    return Ok(None);
                };
                self.transfer(
                    &from_record,
                    "Pitch",
                    format!("{destination}/from/pitch"),
                    None,
                )?;
                GlideFrom::Pitch(
                    synth_core_v2::MidiNote::new(pitch.as_u8())
                        .map_err(|_| ProjectPatternsError::Context)?,
                )
            }
        };
        let time = self.value::<NoteTime>(
            &glide,
            "time",
            format!("{destination}/time"),
            "0.0",
            false,
            Wire::Float,
        )?;
        let interpolation = self.variant(
            &glide,
            "interp",
            format!("{destination}/interpolation"),
            "continuous",
            false,
            &[("Continuous", "continuous"), ("Stepped", "stepped")],
        )?;
        self.unknown(&glide);
        self.transfer(
            record,
            "glide",
            destination.into(),
            Some(if self.repairs == before {
                Normalization::SourceType
            } else {
                Normalization::SourceRepair
            }),
        )?;
        Ok(Some(NoteGlide {
            from,
            time,
            interpolation,
        }))
    }
    fn vibrato(
        &mut self,
        record: &ProjectSourceRecord,
        destination: &str,
    ) -> Result<Option<Vibrato>, ProjectPatternsError> {
        let before = self.repairs;
        let Some(vibrato) = self.block(record, "vibrato", ProjectRecordKind::NoteVibrato)? else {
            self.absent_block(record, "vibrato", destination.into())?;
            return Ok(None);
        };
        let value = Vibrato {
            depth: self.value::<PitchOffset>(
                &vibrato,
                "depth",
                format!("{destination}/depth"),
                "0.0",
                false,
                Wire::Float,
            )?,
            rate: self.value::<ModulationRate>(
                &vibrato,
                "rate",
                format!("{destination}/rate"),
                "0.0",
                false,
                Wire::Float,
            )?,
            delay: self.value::<NoteTime>(
                &vibrato,
                "delay",
                format!("{destination}/delay"),
                "0.0",
                false,
                Wire::Float,
            )?,
            shape: self.variant(
                &vibrato,
                "shape",
                format!("{destination}/shape"),
                "sine",
                false,
                &[
                    ("Sine", "sine"),
                    ("Triangle", "triangle"),
                    ("Square", "square"),
                    ("Saw", "saw"),
                ],
            )?,
        };
        self.unknown(&vibrato);
        self.transfer(
            record,
            "vibrato",
            destination.into(),
            Some(if self.repairs == before {
                Normalization::SourceType
            } else {
                Normalization::SourceRepair
            }),
        )?;
        Ok(Some(value))
    }
    fn expression(
        &mut self,
        record: &ProjectSourceRecord,
        destination: &str,
    ) -> Result<Option<NoteExpression>, ProjectPatternsError> {
        let before = self.repairs;
        let Some(expression) =
            self.block(record, "expression", ProjectRecordKind::NoteExpression)?
        else {
            self.absent_block(record, "expression", destination.into())?;
            return Ok(None);
        };
        let start = self.rows.len();
        let value = NoteExpression {
            vibrato: self.vibrato(&expression, &format!("{destination}/vibrato"))?,
            accent: self.optional::<LinearGain>(
                &expression,
                "accent",
                format!("{destination}/accent"),
                Wire::Float,
                true,
            )?,
            gate: self.unit(
                &expression,
                "gate",
                format!("{destination}/gate"),
                "0.0",
                true,
                true,
            )?,
            ghost: self.value(
                &expression,
                "ghost",
                format!("{destination}/ghost"),
                "false",
                true,
                Wire::Plain,
            )?,
            probability: self.unit(
                &expression,
                "probability",
                format!("{destination}/probability"),
                "0.0",
                true,
                true,
            )?,
        };
        self.unknown(&expression);
        let empty = value.vibrato.is_none()
            && value.accent.is_none()
            && value.gate.is_none()
            && !value.ghost
            && value.probability.is_none();
        if empty {
            // The empty expression becomes native absence. Preserve its actual
            // default-valued fields at that absence, without claiming they were
            // discarded or letting missing-field anchors cover source.
            let rows: Vec<_> = self.rows.drain(start..).collect();
            for row in rows {
                match row {
                    Row::Field(field, _)
                        if matches!(
                            field.origin,
                            metadata::TransferOrigin::Source
                                | metadata::TransferOrigin::RejectedSource
                                | metadata::TransferOrigin::ProjectProjection
                        ) =>
                    {
                        self.rows.push(Row::Field(
                            metadata::Transfer {
                                origin: metadata::TransferOrigin::ProjectProjection,
                                source: field.source,
                                destination: destination.into(),
                                normalization: Some(Normalization::NativeAbsence),
                            },
                            "v1_empty_expression_native_absence_v1".into(),
                        ));
                    }
                    Row::Omitted(..) | Row::RejectedValue(..) => self.rows.push(row),
                    _ => {}
                }
            }
        }
        self.transfer(
            record,
            "expression",
            destination.into(),
            Some(if self.repairs == before {
                Normalization::SourceType
            } else {
                Normalization::SourceRepair
            }),
        )?;
        Ok((!empty).then_some(value))
    }
    fn ornament(
        &mut self,
        record: &ProjectSourceRecord,
        destination: &str,
    ) -> Result<Option<Ornament>, ProjectPatternsError> {
        let before = self.repairs;
        let Some(ornament) = self.block(record, "ornament", ProjectRecordKind::NoteOrnament)?
        else {
            self.absent_block(record, "ornament", destination.into())?;
            return Ok(None);
        };
        let start = self.rows.len();
        if ornament.unknown_fields().next().is_some() {
            self.repairs += 1;
        }
        let value = self.ornament_fields(&ornament, destination)?;
        self.unknown(&ornament);
        if value.checked_span().is_err() {
            let omissions = self
                .rows
                .drain(start..)
                .filter(|row| matches!(row, Row::Omitted(..)))
                .collect::<Vec<_>>();
            self.rows.extend(omissions);
            self.reject_field(record, "ornament")?;
            self.transfer(
                record,
                "ornament",
                destination.into(),
                Some(Normalization::NativeAbsence),
            )?;
            return Ok(None);
        }
        self.transfer(
            record,
            "ornament",
            destination.into(),
            Some(if self.repairs == before {
                Normalization::SourceType
            } else {
                Normalization::SourceRepair
            }),
        )?;
        Ok(Some(value))
    }
    fn ornament_fields(
        &mut self,
        ornament: &ProjectSourceRecord,
        destination: &str,
    ) -> Result<Ornament, ProjectPatternsError> {
        Ok(Ornament {
            count: self.value(
                ornament,
                "count",
                format!("{destination}/count"),
                "2",
                true,
                Wire::U8,
            )?,
            spacing: self.value(
                ornament,
                "spacing",
                format!("{destination}/spacing"),
                "120",
                true,
                Wire::U32,
            )?,
            spacing_curve: self.variant(
                ornament,
                "spacing_curve",
                format!("{destination}/spacing_curve"),
                "even",
                true,
                &[
                    ("Even", "even"),
                    ("Accelerate", "accelerate"),
                    ("Decelerate", "decelerate"),
                ],
            )?,
            dynamics: self.variant(
                ornament,
                "dynamics",
                format!("{destination}/dynamics"),
                "flat",
                true,
                &[
                    ("Flat", "flat"),
                    ("Crescendo", "crescendo"),
                    ("Decrescendo", "decrescendo"),
                ],
            )?,
            placement: self.variant(
                ornament,
                "placement",
                format!("{destination}/placement"),
                "lead_in",
                true,
                &[("LeadIn", "lead_in"), ("OnBeat", "on_beat")],
            )?,
            pitch_offset: self.value(
                ornament,
                "pitch_offset",
                format!("{destination}/pitch_offset"),
                "0.0",
                true,
                Wire::Float,
            )?,
            grace_gate: self
                .unit(
                    ornament,
                    "grace_gate",
                    format!("{destination}/grace_gate"),
                    "0.5",
                    true,
                    false,
                )?
                .ok_or(ProjectPatternsError::Context)?,
        })
    }
    pub(super) fn note(
        &mut self,
        record: &ProjectSourceRecord,
        id: NoteId,
        destination: &str,
        lane_destination: String,
        graph: Option<synth_project_v2::identity::GraphId>,
    ) -> Result<(Note, VoiceLaneIndex), ProjectPatternsError> {
        let start = self.value::<ClipTick>(
            record,
            "start",
            format!("{destination}/start"),
            "0",
            false,
            Wire::U32,
        )?;
        let mut duration = self.optional::<TickSpan>(
            record,
            "duration",
            format!("{destination}/duration"),
            Wire::U32,
            record.shape() == SourceRecordShape::Object,
        )?;
        if duration.is_some_and(|duration| start.as_u64().checked_add(duration.as_u64()).is_none())
        {
            duration = None;
            let Some(Row::Field(..)) = self.rows.pop() else {
                return Err(ProjectPatternsError::Context);
            };
            self.transfer_policy(
                record,
                "duration",
                format!("{destination}/duration"),
                Some(Normalization::NativeAbsence),
                "native_note_end_overflow_absence_v1".into(),
            )?;
        }
        let pitch: synth_core::MidiNote = self.value(
            record,
            "pitch",
            format!("{destination}/pitch"),
            "60",
            false,
            Wire::Plain,
        )?;
        let note = Note {
            id,
            start,
            duration,
            pitch: synth_core_v2::MidiNote::new(pitch.as_u8())
                .map_err(|_| ProjectPatternsError::Context)?,
            velocity: NoteVelocity::new(
                self.unit(
                    record,
                    "velocity",
                    format!("{destination}/velocity"),
                    "0.78740156",
                    false,
                    false,
                )?
                .ok_or(ProjectPatternsError::Context)?,
            ),
            legato: self.value(
                record,
                "legato",
                format!("{destination}/legato"),
                "false",
                true,
                Wire::Plain,
            )?,
            glide: self.glide(record, &format!("{destination}/glide"))?,
            expression: self.expression(record, &format!("{destination}/expression"))?,
            ornament: self.ornament(record, &format!("{destination}/ornament"))?,
            note_graph: graph,
        };
        if note.note_graph.is_some() && note.ornament.is_some() {
            self.capability(
                record.path().clone(),
                id,
                "v1_note_graph_ornament_pipeline_not_qualified",
            );
        }
        let lane =
            self.value::<VoiceLaneIndex>(record, "lane", lane_destination, "0", true, Wire::Plain)?;
        if let Some(field) = record.field("track")? {
            self.rows
                .push(Row::Omitted(field.path().clone(), Omission::SourceIgnored));
        }
        self.unknown(record);
        note.validate().map_err(|_| ProjectPatternsError::Context)?;
        Ok((note, lane))
    }
}
