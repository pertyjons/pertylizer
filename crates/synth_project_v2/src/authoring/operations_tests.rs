//! Private counter controls exercise the real facade, without public fault APIs.
#[path = "../../tests/support/note_rack_fixture.rs"]
mod canonical_fixture;
use super::*;
use crate::{
    authoring::revision::{OpenInstanceCount, OpenInstanceRegistry},
    sampling::UnitValue,
    values::ProjectColor,
};
fn core() -> ApplicationCore {
    let (candidate, assets) = canonical_fixture::fixture();
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(candidate, assets)
        .unwrap();
    ApplicationCore::new(
        owner,
        ApplicationLimits {
            operations: OperationCount::new(8),
            document_bytes: DocumentByteCount::new(1_000_000),
            history_units: HistoryUnitCount::new(8),
        },
    )
    .unwrap()
}
fn edit() -> AtomicEdit {
    AtomicEdit::single(ProjectOperation::CreateTrack(CreateTrack::Instrument {
        metadata: TrackMetadata {
            name: "Counter control".into(),
            description: String::new(),
            color: ProjectColor::new([0; 4]),
        },
        instrument: None,
        mix: TrackPerformanceMix {
            volume: UnitValue::try_from(1.0).unwrap(),
            pan: Pan::try_from(0.0).unwrap(),
            mute: false,
        },
        sends: vec![],
    }))
}
#[test]
fn exhausted_operation_counter_rejects_before_admission_without_wrapping() {
    let mut core = core();
    core.last_operation = OperationOrdinal(u64::MAX - 1);
    let first = core
        .execute(
            core.snapshot().revision().expected(),
            AtomicEdit::new(vec![]),
        )
        .unwrap();
    assert_eq!(first.id().ordinal().as_u64(), u64::MAX);
    let before = core.snapshot();
    assert!(matches!(
        core.execute(before.revision().expected(), edit()),
        Err(OperationAdmissionError::CounterExhausted)
    ));
    assert_eq!(core.last_operation.as_u64(), u64::MAX);
    assert_eq!(core.snapshot().revision(), before.revision());
    assert_eq!(core.snapshot().document(), before.document());
    assert!(core.history().is_empty());
}
#[test]
fn revision_exhaustion_rolls_back_fresh_domain_ids_but_allows_noop() {
    let mut core = core();
    core.owner.exhaust_revision_for_test();
    let before = core.snapshot();
    let refused = core.execute(before.revision().expected(), edit()).unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(
        refused.diagnostics()[0].code,
        DiagnosticCode::CounterExhausted
    );
    assert!(refused.created().is_empty());
    assert!(refused.affected().is_empty());
    assert_eq!(core.snapshot().document(), before.document());
    assert_eq!(core.snapshot().revision(), before.revision());
    assert!(core.history().is_empty());
    let noop = core
        .execute(before.revision().expected(), AtomicEdit::new(vec![]))
        .unwrap();
    assert_eq!(noop.effect(), OperationEffect::None);
    assert!(noop.diagnostics().is_empty());
    assert_eq!(noop.result_revision(), before.revision());
}
#[test]
fn returned_history_reservation_failure_is_atomic_and_retryable() {
    // Real TryReserveError through the same pre-publication reservation helper.
    let mut core = core();
    let before = core.snapshot();
    let refused = core
        .execute_with_reservation(before.revision().expected(), edit(), |history| {
            history.try_reserve(usize::MAX)
        })
        .unwrap();
    assert_eq!(refused.effect(), OperationEffect::None);
    assert_eq!(refused.diagnostics()[0].code, DiagnosticCode::ResourceLimit);
    assert!(refused.created().is_empty());
    assert_eq!(core.snapshot().document(), before.document());
    assert_eq!(core.snapshot().revision(), before.revision());
    assert!(core.history().is_empty());
    let retry = core.execute(before.revision().expected(), edit()).unwrap();
    assert_eq!(retry.effect(), OperationEffect::Complete);
    assert_eq!(core.history().len(), 1);
}

#[test]
fn internal_preparation_failures_are_distinct_from_invalid_user_operations() {
    let encoding = serde_json::from_str::<u8>("{}").unwrap_err();
    let script = crate::script_parameters::ScriptParameterStateError::History(
        crate::scripts::ScriptDataError::HistoryConflict,
    );
    for error in [
        RevisionError::Encoding(encoding),
        RevisionError::Script(script),
        RevisionError::ForeignNamespace,
        RevisionError::ForeignPreparation,
        RevisionError::Mint(crate::authoring::revision::InstanceMintError::Capacity),
    ] {
        let diagnostic = revision_diagnostic(error);
        assert_eq!(diagnostic.code, DiagnosticCode::InternalFailure);
        assert_eq!(diagnostic.path, DiagnosticPath::Candidate);
    }
    let failure = Vec::<u8>::new().try_reserve(usize::MAX).unwrap_err();
    let resource = revision_diagnostic(RevisionError::Asset(
        crate::assets::AssetError::Allocation(failure),
    ));
    assert_eq!(resource.code, DiagnosticCode::ResourceLimit);
    let id = format!("sha256:{}", "0".repeat(64)).parse().unwrap();
    let missing = revision_diagnostic(RevisionError::Asset(crate::assets::AssetError::Missing(id)));
    assert_eq!(missing.code, DiagnosticCode::ReferenceMissing);
    assert_eq!(missing.path, DiagnosticPath::Asset(id));
}

#[test]
fn declaration_defects_are_internal_and_unavailable_qualified_references_are_missing() {
    use crate::{document::DocumentError, identity_table::EntityOwner};
    let expected = EntityIdentity::of(TrackId::try_from(7).unwrap());
    let other_kind = EntityIdentity::of(NodeId::try_from(7).unwrap());
    let other_owner = EntityOwner::Entity(EntityIdentity::of(GraphId::try_from(8).unwrap()));
    for cause in [
        IdentityTableError::Missing(expected),
        IdentityTableError::KindMismatch {
            expected,
            actual: other_kind,
        },
        IdentityTableError::OwnerMismatch {
            entity: expected,
            expected: EntityOwner::Document,
            actual: other_owner,
        },
    ] {
        let reference = document_diagnostic(&DocumentError::Reference {
            field: "test.target",
            error: cause,
        });
        assert_eq!(reference.code, DiagnosticCode::ReferenceMissing);
        assert_eq!(reference.path, DiagnosticPath::Entity(expected));
        let declaration = document_diagnostic(&DocumentError::Identity(cause));
        assert_eq!(declaration.code, DiagnosticCode::InternalFailure);
        assert_eq!(declaration.path, DiagnosticPath::Entity(expected));
    }
    for cause in [
        IdentityTableError::Duplicate {
            first: expected,
            second: other_kind,
        },
        IdentityTableError::BeyondHighWater(expected),
        IdentityTableError::OwnershipCycle(expected),
    ] {
        assert_eq!(
            document_diagnostic(&DocumentError::Identity(cause)).code,
            DiagnosticCode::InternalFailure
        );
    }
}

#[test]
fn unavailable_graph_and_node_roles_are_missing_qualified_targets() {
    use crate::document::DocumentError;
    let graph = EntityIdentity::of(GraphId::try_from(7).unwrap());
    let node = EntityIdentity::of(NodeId::try_from(8).unwrap());
    for (error, target) in [
        (
            DocumentError::GraphRole {
                field: "test.graph",
                target: graph,
            },
            graph,
        ),
        (
            DocumentError::NodeRole {
                field: "test.node",
                target: node,
            },
            node,
        ),
    ] {
        let diagnostic = document_diagnostic(&error);
        assert_eq!(diagnostic.code, DiagnosticCode::ReferenceMissing);
        assert_eq!(diagnostic.path, DiagnosticPath::Entity(target));
    }
}
