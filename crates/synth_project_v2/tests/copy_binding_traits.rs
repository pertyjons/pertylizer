//! Public preparation contexts retain their auto-trait boundary across auditing.

use std::panic::{RefUnwindSafe, UnwindSafe};
use synth_project_v2::authoring::copy::{
    CopyIdentityPlan, CopyModelBindings, CopyReferenceBindings, CopySourceId,
};

fn assert_preparation_traits<T: Send + Sync + UnwindSafe + RefUnwindSafe>() {}

#[test]
fn preparation_contexts_preserve_send_sync_and_unwind_traits() {
    assert_preparation_traits::<CopyIdentityPlan>();
    assert_preparation_traits::<CopySourceId<synth_project_v2::identity::NodeId>>();
    assert_preparation_traits::<CopyReferenceBindings<'static>>();
    assert_preparation_traits::<CopyModelBindings<'static>>();
}
