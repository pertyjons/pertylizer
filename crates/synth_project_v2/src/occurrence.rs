//! Full logical note provenance for saved-input compilation. These values are
//! neither persisted entities nor compact execution handles or admission proofs.

use crate::{
    document::ProjectDocument,
    identity::{GraphId, NodeId, NoteId, PatternId, PlacementId, ProjectNamespace},
    note_grid::{ArpMode, NoteGridConfig},
    notes::OrnamentPlacement,
    timeline::Placement,
};
use thiserror::Error;

macro_rules! coordinate {
    ($name:ident, $raw:ty) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        #[must_use]
        pub struct $name($raw);
        impl $name {
            pub const fn new(value: $raw) -> Self {
                Self(value)
            }
            pub const fn get(self) -> $raw {
                self.0
            }
        }
    };
}

coordinate!(PlacementPass, u64);
coordinate!(TransportPass, u64);
coordinate!(EmissionOrdinal, u32);
// Signed derived local time; timing admission later checks renderer range.
coordinate!(LocalNoteTick, i128);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteHost {
    Pattern(PatternId),
    Note(NoteId),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteOrigin {
    Authored(NoteId),
    Generated {
        host: NoteHost,
        node: NodeId,
        trigger: LocalNoteTick,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EmissionRole {
    ChordTone(EmissionOrdinal),
    /// The produced step's local output tick, never the held input's onset.
    ArpeggiatorVoice {
        step_tick: LocalNoteTick,
        voice: EmissionOrdinal,
    },
    DelayEcho(EmissionOrdinal),
    RatchetHit(EmissionOrdinal),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EmissionStep {
    Ornament {
        hit: EmissionOrdinal,
    },
    Node {
        host: NoteHost,
        node: NodeId,
        role: EmissionRole,
    },
}

/// Namespace-qualified, unreduced logical occurrence. Equality/order compare the
/// entire value. Storage order, played key and execution handles are absent.
///
/// ```compile_fail
/// use synth_project_v2::occurrence::LogicalNoteOccurrence;
/// fn persist(value: &LogicalNoteOccurrence) -> Result<String, serde_json::Error> {
///     serde_json::to_string(value)
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LogicalNoteOccurrence {
    namespace: ProjectNamespace,
    placement: Option<PlacementId>,
    pattern: PatternId,
    placement_pass: PlacementPass,
    transport_pass: TransportPass,
    origin: NoteOrigin,
    path: Vec<EmissionStep>,
}
impl LogicalNoteOccurrence {
    pub const fn namespace(&self) -> ProjectNamespace {
        self.namespace
    }
    pub const fn placement(&self) -> Option<PlacementId> {
        self.placement
    }
    pub const fn pattern(&self) -> PatternId {
        self.pattern
    }
    pub const fn placement_pass(&self) -> PlacementPass {
        self.placement_pass
    }
    pub const fn transport_pass(&self) -> TransportPass {
        self.transport_pass
    }
    pub const fn origin(&self) -> NoteOrigin {
        self.origin
    }
    pub fn path(&self) -> &[EmissionStep] {
        &self.path
    }
    pub(crate) fn path_capacity(&self) -> usize {
        self.path.capacity()
    }
    pub(crate) fn try_copy(&self) -> Result<Self, OccurrenceError> {
        self.copy_with_step(None)
    }
    fn copy_with_step(&self, step: Option<EmissionStep>) -> Result<Self, OccurrenceError> {
        self.copy_with_allocator(step, |path, count| path.try_reserve_exact(count))
    }
    fn copy_with_allocator(
        &self,
        step: Option<EmissionStep>,
        allocate: impl FnOnce(
            &mut Vec<EmissionStep>,
            usize,
        ) -> Result<(), std::collections::TryReserveError>,
    ) -> Result<Self, OccurrenceError> {
        let count = self
            .path
            .len()
            .checked_add(usize::from(step.is_some()))
            .ok_or(OccurrenceError::StorageLayout)?;
        let _layout = path_layout(count)?;
        let mut path = Vec::new();
        allocate(&mut path, count).map_err(|_| OccurrenceError::StorageAllocation)?;
        if !path.is_empty() || path.capacity() != count {
            return Err(OccurrenceError::StorageCapacity);
        }
        for item in self.path.iter().copied().chain(step) {
            if path.len() == path.capacity() {
                return Err(OccurrenceError::StorageCapacity);
            }
            path.push(item);
        }
        Ok(Self {
            namespace: self.namespace,
            placement: self.placement,
            pattern: self.pattern,
            placement_pass: self.placement_pass,
            transport_pass: self.transport_pass,
            origin: self.origin,
            path,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OccurrenceError {
    #[error("placement is missing or is not a pattern placement")]
    Placement,
    #[error("pattern is missing")]
    Pattern,
    #[error("note does not belong to the placed pattern")]
    NoteOwner,
    #[error("logical source belongs to another project namespace or placement source")]
    SourceContext,
    #[error("node does not belong to the host's bound note graph")]
    NodeOwner,
    #[error("node is not the requested kind of generator/emitter")]
    NodeKind,
    #[error("source note has no multi-hit ornament")]
    Ornament,
    #[error("emission path is not canonical in this snapshot")]
    NonCanonicalPath,
    #[error("note-scoped host does not own this source")]
    Host,
    #[error("emission ordinal is outside the declared source operation")]
    Ordinal,
    #[error("emission step violates note-before-pattern source staging")]
    Stage,
    #[error("occurrence path storage layout overflows")]
    StorageLayout,
    #[error("occurrence path allocation refused")]
    StorageAllocation,
    #[error("occurrence path storage grant/capacity violated")]
    StorageCapacity,
}
enum EmissionAction {
    Preserve,
    Append,
}

impl ProjectDocument {
    /// Describe the source coordinate, including hidden notes. Construction is
    /// not a claim that this source emits in a requested playback window.
    pub fn note_occurrence(
        &self,
        placement: PlacementId,
        note: NoteId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
    ) -> Result<LogicalNoteOccurrence, OccurrenceError> {
        let pattern = self.occurrence_pattern(placement)?;
        if !pattern.notes.iter().any(|source| source.id == note) {
            return Err(OccurrenceError::NoteOwner);
        }
        Ok(LogicalNoteOccurrence {
            namespace: self.data().allocation.namespace(),
            placement: Some(placement),
            pattern: pattern.id,
            placement_pass,
            transport_pass,
            origin: NoteOrigin::Authored(note),
            path: vec![],
        })
    }
    /// Describe an authored note occurrence directly on an unplaced pattern.
    pub(crate) fn pattern_note_occurrence(
        &self,
        pattern: PatternId,
        note: NoteId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
    ) -> Result<LogicalNoteOccurrence, OccurrenceError> {
        let pattern = self.direct_pattern(pattern)?;
        if !pattern.notes.iter().any(|source| source.id == note) {
            return Err(OccurrenceError::NoteOwner);
        }
        Ok(LogicalNoteOccurrence {
            namespace: self.data().allocation.namespace(),
            placement: None,
            pattern: pattern.id,
            placement_pass,
            transport_pass,
            origin: NoteOrigin::Authored(note),
            path: vec![],
        })
    }
    pub fn generated_occurrence(
        &self,
        placement: PlacementId,
        host: NoteHost,
        node: NodeId,
        trigger: LocalNoteTick,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
    ) -> Result<LogicalNoteOccurrence, OccurrenceError> {
        let pattern = self.occurrence_pattern(placement)?;
        let config = self.occurrence_node(pattern, host, node)?;
        if !matches!(config, NoteGridConfig::Euclidean { .. }) {
            return Err(OccurrenceError::NodeKind);
        }
        Ok(LogicalNoteOccurrence {
            namespace: self.data().allocation.namespace(),
            placement: Some(placement),
            pattern: pattern.id,
            placement_pass,
            transport_pass,
            origin: NoteOrigin::Generated {
                host,
                node,
                trigger,
            },
            path: vec![],
        })
    }
    /// Describe a generated note occurrence directly on an unplaced pattern.
    pub(crate) fn pattern_generated_occurrence(
        &self,
        pattern: PatternId,
        host: NoteHost,
        node: NodeId,
        trigger: LocalNoteTick,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
    ) -> Result<LogicalNoteOccurrence, OccurrenceError> {
        let pattern = self.direct_pattern(pattern)?;
        let config = self.occurrence_node(pattern, host, node)?;
        if !matches!(config, NoteGridConfig::Euclidean { .. }) {
            return Err(OccurrenceError::NodeKind);
        }
        Ok(LogicalNoteOccurrence {
            namespace: self.data().allocation.namespace(),
            placement: None,
            pattern: pattern.id,
            placement_pass,
            transport_pass,
            origin: NoteOrigin::Generated {
                host,
                node,
                trigger,
            },
            path: vec![],
        })
    }
    /// Append a semantic creation branch. Ornament main hits preserve the
    /// incoming identity; their duplicate representation is normalized away.
    /// Non-creating transforms (including Script) pass the identity through.
    /// Timing is separate; arpeggiator roles identify the actual output step.
    /// A qualified compiler creates one note record and carries this same value
    /// to its on and release edges rather than independently renaming an off.
    pub fn append_note_emission(
        &self,
        source: &LogicalNoteOccurrence,
        step: EmissionStep,
    ) -> Result<LogicalNoteOccurrence, OccurrenceError> {
        self.check_occurrence(source)?;
        if matches!(
            self.check_emission(source, &source.path, step)?,
            EmissionAction::Preserve
        ) {
            return source.copy_with_step(None);
        }
        source.copy_with_step(Some(step))
    }
    fn occurrence_pattern(
        &self,
        placement: PlacementId,
    ) -> Result<&crate::patterns::Pattern, OccurrenceError> {
        let Some(Placement::Pattern(placement)) =
            self.data().placements.iter().find(|p| p.id() == placement)
        else {
            return Err(OccurrenceError::Placement);
        };
        self.data()
            .patterns
            .iter()
            .find(|pattern| pattern.id == placement.pattern)
            .ok_or(OccurrenceError::Placement)
    }
    fn direct_pattern(
        &self,
        pattern: PatternId,
    ) -> Result<&crate::patterns::Pattern, OccurrenceError> {
        self.data()
            .patterns
            .iter()
            .find(|candidate| candidate.id == pattern)
            .ok_or(OccurrenceError::Pattern)
    }
    fn occurrence_pattern_for(
        &self,
        placement: Option<PlacementId>,
        pattern: PatternId,
    ) -> Result<&crate::patterns::Pattern, OccurrenceError> {
        match placement {
            Some(placement) => {
                let resolved = self.occurrence_pattern(placement)?;
                if resolved.id != pattern {
                    return Err(OccurrenceError::SourceContext);
                }
                Ok(resolved)
            }
            None => self.direct_pattern(pattern),
        }
    }
    fn occurrence_node(
        &self,
        pattern: &crate::patterns::Pattern,
        host: NoteHost,
        node: NodeId,
    ) -> Result<&NoteGridConfig, OccurrenceError> {
        let graph: Option<GraphId> = match host {
            NoteHost::Pattern(id) if id == pattern.id => pattern.note_graph,
            NoteHost::Pattern(_) => return Err(OccurrenceError::Host),
            NoteHost::Note(id) => {
                pattern
                    .notes
                    .iter()
                    .find(|note| note.id == id)
                    .ok_or(OccurrenceError::NoteOwner)?
                    .note_graph
            }
        };
        self.data()
            .note_graphs
            .iter()
            .find(|candidate| Some(candidate.id) == graph)
            .and_then(|graph| graph.nodes.iter().find(|candidate| candidate.id == node))
            .map(|node| &node.config)
            .ok_or(OccurrenceError::NodeOwner)
    }
    fn check_occurrence(&self, source: &LogicalNoteOccurrence) -> Result<(), OccurrenceError> {
        if source.namespace != self.data().allocation.namespace() {
            return Err(OccurrenceError::SourceContext);
        }
        let pattern = self.occurrence_pattern_for(source.placement, source.pattern)?;
        match source.origin {
            NoteOrigin::Authored(note) => {
                if !pattern.notes.iter().any(|candidate| candidate.id == note) {
                    return Err(OccurrenceError::NoteOwner);
                }
            }
            NoteOrigin::Generated { host, node, .. } => {
                if !matches!(
                    self.occurrence_node(pattern, host, node)?,
                    NoteGridConfig::Euclidean { .. }
                ) {
                    return Err(OccurrenceError::NodeKind);
                }
            }
        }
        // Recheck the full prefix against this snapshot: old metadata cannot
        // smuggle a removed node or changed operation into a new compilation.
        for (end, step) in source.path.iter().enumerate() {
            // enumerate proves end < path.len(); this is the original prefix.
            if matches!(
                self.check_emission(source, &source.path[..end], *step)?,
                EmissionAction::Preserve
            ) {
                return Err(OccurrenceError::NonCanonicalPath);
            }
        }
        Ok(())
    }
    fn check_emission(
        &self,
        source: &LogicalNoteOccurrence,
        prefix: &[EmissionStep],
        step: EmissionStep,
    ) -> Result<EmissionAction, OccurrenceError> {
        let pattern = self.occurrence_pattern_for(source.placement, source.pattern)?;
        match step {
            EmissionStep::Ornament { hit, .. } => {
                if !prefix.is_empty() {
                    return Err(OccurrenceError::Stage);
                }
                let NoteOrigin::Authored(id) = source.origin else {
                    return Err(OccurrenceError::NodeKind);
                };
                let ornament = pattern
                    .notes
                    .iter()
                    .find(|note| note.id == id)
                    .and_then(|note| note.ornament.as_ref())
                    .ok_or(OccurrenceError::Ornament)?;
                let count = ornament.count.as_u32();
                if count <= 1 {
                    return Err(OccurrenceError::Ornament);
                }
                if hit.get() >= count {
                    return Err(OccurrenceError::Ordinal);
                }
                let main = match ornament.placement {
                    OrnamentPlacement::LeadIn => count - 1,
                    OrnamentPlacement::OnBeat => 0,
                };
                if hit.get() == main {
                    return Ok(EmissionAction::Preserve);
                }
            }
            EmissionStep::Node {
                host, node, role, ..
            } => {
                if let NoteHost::Note(note) = host {
                    let owner = match source.origin {
                        NoteOrigin::Authored(id) => Some(id),
                        NoteOrigin::Generated {
                            host: NoteHost::Note(id),
                            ..
                        } => Some(id),
                        _ => None,
                    };
                    if owner != Some(note) {
                        return Err(OccurrenceError::Host);
                    }
                    if prefix.iter().any(|step| {
                        matches!(
                            step,
                            EmissionStep::Node {
                                host: NoteHost::Pattern(_),
                                ..
                            }
                        )
                    }) {
                        return Err(OccurrenceError::Stage);
                    }
                }
                let config = self.occurrence_node(pattern, host, node)?;
                let valid = match (config, role) {
                    (
                        NoteGridConfig::Chord {
                            intervals,
                            selection,
                            ..
                        },
                        EmissionRole::ChordTone(index),
                    ) => usize::try_from(index.get())
                        .is_ok_and(|index| index < selection.active_intervals(intervals).len()),
                    (
                        NoteGridConfig::Arpeggiator(arp),
                        EmissionRole::ArpeggiatorVoice { voice: index, .. },
                    ) => arp.mode == ArpMode::Chord || index.get() == 0,
                    (
                        NoteGridConfig::Delay { delay, repeats, .. },
                        EmissionRole::DelayEcho(index),
                    ) => {
                        delay.effective_spacing().is_some()
                            && index.get() > 0
                            && index.get() <= repeats.effective().get()
                    }
                    (
                        NoteGridConfig::Ratchet {
                            step_length, count, ..
                        },
                        EmissionRole::RatchetHit(index),
                    ) => step_length.as_u64() > 0 && count.get() > 1 && index.get() < count.get(),
                    _ => return Err(OccurrenceError::NodeKind),
                };
                if !valid {
                    return Err(OccurrenceError::Ordinal);
                }
            }
        }
        Ok(EmissionAction::Append)
    }
}

#[cfg(test)]
mod random_profile_tests {
    use super::*;
    use crate::{
        note_grid::NoteRandomSeed,
        note_random::{NodeRandomDomain, NoteRandomContext},
        values::ProjectSeed,
    };

    fn source() -> LogicalNoteOccurrence {
        LogicalNoteOccurrence {
            namespace: ProjectNamespace::from_bytes([
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
            ]),
            placement: Some(PlacementId::try_from(5).unwrap()),
            pattern: PatternId::try_from(6).unwrap(),
            placement_pass: PlacementPass::new(2),
            transport_pass: TransportPass::new(3),
            origin: NoteOrigin::Authored(NoteId::try_from(7).unwrap()),
            path: vec![
                EmissionStep::Ornament {
                    hit: EmissionOrdinal::new(0),
                },
                EmissionStep::Node {
                    host: NoteHost::Note(NoteId::try_from(7).unwrap()),
                    node: NodeId::try_from(8).unwrap(),
                    role: EmissionRole::ChordTone(EmissionOrdinal::new(2)),
                },
                EmissionStep::Node {
                    host: NoteHost::Pattern(PatternId::try_from(6).unwrap()),
                    node: NodeId::try_from(9).unwrap(),
                    role: EmissionRole::ArpeggiatorVoice {
                        step_tick: LocalNoteTick::new(-240),
                        voice: EmissionOrdinal::new(1),
                    },
                },
            ],
        }
    }
    #[test]
    fn script_vm_seed_matches_independent_sha256_and_splitmix_golden() {
        // Python hashlib/struct fixed-width oracle, domain 6, both passes and
        // fixed local role seed zero. VM initialization uses instance zero.
        let base = source();
        let owner = NoteHost::Pattern(base.pattern);
        let node = NodeId::try_from(10).unwrap();
        let context = NoteRandomContext::new(ProjectSeed::new(0x0102_0304_0506_0708));
        let draw = context.node_draw(
            NodeRandomDomain::ScriptEvent,
            &base,
            owner,
            node,
            NoteRandomSeed::new(0),
        );
        assert_eq!(
            draw.fingerprint(),
            [
                0xd8, 0x35, 0x3e, 0x15, 0xaf, 0xb7, 0xdd, 0x90, 0xef, 0xcd, 0xc0, 0x08, 0x40, 0xee,
                0xaf, 0x9d, 0xc2, 0x1c, 0x3c, 0x77, 0x44, 0xb7, 0x54, 0x32, 0x27, 0xaa, 0xec, 0x4a,
                0xdd, 0xac, 0x86, 0xb5
            ]
        );
        assert_eq!(draw.vm_seed().get(), 0xd8353e15afb7dd90);
        let (program, _) = synth_script_v2::compile_note_portable("out.vel = rand(0, 1)").unwrap();
        let actual = program
            .unwrap()
            .eval_note(
                &[],
                &mut synth_script_v2::RegisterFile::new(0, draw.vm_seed().get()),
            )
            .unwrap();
        assert_eq!(actual.vel.unwrap().to_bits(), 0x3d5e4b60);
        for (context, owner, node) in [
            (context, NoteHost::Note(NoteId::try_from(7).unwrap()), node),
            (
                context,
                owner,
                NodeId::try_from((1_u64 << 63) + 10).unwrap(),
            ),
            (
                NoteRandomContext::new(ProjectSeed::new(1_u64 << 63)),
                owner,
                node,
            ),
        ] {
            assert_ne!(
                draw.fingerprint(),
                context
                    .node_draw(
                        NodeRandomDomain::ScriptEvent,
                        &base,
                        owner,
                        node,
                        NoteRandomSeed::new(0)
                    )
                    .fingerprint()
            );
        }
        for changed in [
            LogicalNoteOccurrence {
                placement_pass: PlacementPass::new(3),
                ..base.clone()
            },
            LogicalNoteOccurrence {
                transport_pass: TransportPass::new(4),
                ..base.clone()
            },
            LogicalNoteOccurrence {
                namespace: ProjectNamespace::from_bytes([1; 16]),
                ..base.clone()
            },
        ] {
            assert_ne!(
                draw.fingerprint(),
                context
                    .node_draw(
                        NodeRandomDomain::ScriptEvent,
                        &changed,
                        owner,
                        node,
                        NoteRandomSeed::new(0)
                    )
                    .fingerprint()
            );
        }
    }
    fn fingerprint(source: &LogicalNoteOccurrence) -> [u8; 32] {
        NoteRandomContext::new(ProjectSeed::new(0x0102_0304_0506_0708))
            .node_draw(
                NodeRandomDomain::HumanizeVelocity,
                source,
                NoteHost::Pattern(PatternId::try_from(6).unwrap()),
                NodeId::try_from(10).unwrap(),
                NoteRandomSeed::new(0x1112_1314_1516_1718),
            )
            .fingerprint()
    }
    #[test]
    fn native_note_random_v1_matches_an_independently_encoded_golden_vector() {
        // Python hashlib/struct oracle over the documented v1 fields, not Rust's
        // Debug/Hash/serde output. This pins signs, byte order, tags and framing.
        assert_eq!(
            fingerprint(&source()),
            [
                0x4a, 0xbc, 0x14, 0x94, 0xc7, 0x28, 0xd7, 0xfe, 0x4f, 0xea, 0x44, 0x87, 0x45, 0x86,
                0xe6, 0x73, 0x37, 0x29, 0x75, 0x6d, 0xf3, 0xe8, 0x74, 0x9b, 0xea, 0x0a, 0x4e, 0x8f,
                0x55, 0x82, 0xd8, 0x6c
            ]
        );
    }
    #[test]
    fn full_width_namespace_ids_origins_and_emission_coordinates_enter_the_draw() {
        let base = source();
        let expected = fingerprint(&base);
        let mut variants = vec![];
        for byte in 0..16 {
            let mut changed = base.clone();
            let mut bytes = *changed.namespace.as_bytes();
            bytes[byte] ^= 0x80;
            changed.namespace = ProjectNamespace::from_bytes(bytes);
            variants.push(changed);
        }
        let mut changed = base.clone();
        changed.placement = Some(PlacementId::try_from((1_u64 << 63) + 5).unwrap());
        variants.push(changed);
        let mut changed = base.clone();
        changed.placement = None;
        variants.push(changed);
        let mut changed = base.clone();
        changed.pattern = PatternId::try_from((1_u64 << 63) + 6).unwrap();
        variants.push(changed);
        let mut changed = base.clone();
        changed.origin = NoteOrigin::Authored(NoteId::try_from((1_u64 << 63) + 7).unwrap());
        variants.push(changed);
        for trigger in [-240, -239] {
            let mut changed = base.clone();
            changed.origin = NoteOrigin::Generated {
                host: NoteHost::Pattern(base.pattern),
                node: NodeId::try_from(8).unwrap(),
                trigger: LocalNoteTick::new(trigger),
            };
            variants.push(changed);
        }
        for role in [
            EmissionRole::ChordTone(EmissionOrdinal::new(3)),
            EmissionRole::DelayEcho(EmissionOrdinal::new(2)),
            EmissionRole::RatchetHit(EmissionOrdinal::new(2)),
            EmissionRole::ArpeggiatorVoice {
                step_tick: LocalNoteTick::new(-239),
                voice: EmissionOrdinal::new(1),
            },
        ] {
            let mut changed = base.clone();
            changed.path[1] = EmissionStep::Node {
                host: NoteHost::Note(NoteId::try_from(7).unwrap()),
                node: NodeId::try_from(8).unwrap(),
                role,
            };
            variants.push(changed);
        }
        let mut changed = base.clone();
        changed.path.reverse();
        variants.push(changed);
        let mut changed = base.clone();
        changed.path.pop();
        variants.push(changed);
        let mut changed = base.clone();
        changed.path[0] = EmissionStep::Ornament {
            hit: EmissionOrdinal::new(1),
        };
        variants.push(changed);
        for variant in variants {
            assert_ne!(fingerprint(&variant), expected);
        }
    }
    #[test]
    fn pass_policy_and_node_domains_are_explicit_and_probability_endpoints_are_exact() {
        let base = source();
        let mut repeated = base.clone();
        repeated.placement_pass = PlacementPass::new(9);
        repeated.transport_pass = TransportPass::new(10);
        let random = NoteRandomContext::new(ProjectSeed::new(1));
        assert_ne!(
            random.note_probability(&base).fingerprint(),
            random.note_probability(&repeated).fingerprint()
        );
        let owner = NoteHost::Pattern(base.pattern);
        let node = NodeId::try_from(10).unwrap();
        let seed = NoteRandomSeed::new(1);
        let mut domains = std::collections::BTreeSet::new();
        for domain in [
            NodeRandomDomain::GraphProbability,
            NodeRandomDomain::HumanizeVelocity,
            NodeRandomDomain::HumanizeDuration,
        ] {
            let draw = random.node_draw(domain, &base, owner, node, seed);
            assert_eq!(
                draw.fingerprint(),
                random
                    .node_draw(domain, &repeated, owner, node, seed)
                    .fingerprint()
            );
            assert!((0.0..1.0).contains(&draw.unit()));
            assert!(!draw.keeps(crate::sampling::UnitValue::MIN));
            assert!(draw.keeps(crate::sampling::UnitValue::MAX));
            domains.insert(draw.fingerprint());
        }
        assert_eq!(domains.len(), 3);
        let original = random
            .node_draw(NodeRandomDomain::HumanizeVelocity, &base, owner, node, seed)
            .fingerprint();
        for (context, owner, node, seed) in [
            (
                NoteRandomContext::new(ProjectSeed::new(2)),
                owner,
                node,
                seed,
            ),
            (
                random,
                NoteHost::Note(NoteId::try_from(6).unwrap()),
                node,
                seed,
            ),
            (
                random,
                owner,
                NodeId::try_from((1_u64 << 63) + 10).unwrap(),
                seed,
            ),
            (random, owner, node, NoteRandomSeed::new((1_u64 << 63) + 1)),
        ] {
            assert_ne!(
                context
                    .node_draw(NodeRandomDomain::HumanizeVelocity, &base, owner, node, seed)
                    .fingerprint(),
                original
            );
        }
    }
}

#[cfg(test)]
#[path = "occurrence_original.rs"]
pub(crate) mod original;

fn path_layout(count: usize) -> Result<std::alloc::Layout, OccurrenceError> {
    std::alloc::Layout::array::<EmissionStep>(count).map_err(|_| OccurrenceError::StorageLayout)
}
#[cfg(test)]
#[path = "occurrence_storage_tests.rs"]
mod storage_tests;
