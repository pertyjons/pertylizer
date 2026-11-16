from pathlib import Path
import json, shutil
root=Path('.codex/checkpoints/phase10b-2026-11-05/replacement-inventory')
results=json.loads((root/'gate/results.json').read_text())
assert len(results)==33 and all(r['exit']==0 and r['unchanged'] for r in results)
assert (root/'review-exit.txt').read_text().strip()=='0'
# Run only after reading and accepting the independent review's actual findings.
shutil.copyfile(root/'review.log','plans/v2/reviews/phase-10b-replacement-inventory-review.txt')
p=Path('plans/v2/reviews/phase-10b-exit-quality-results.json');receipt=json.loads(p.read_text())
receipt['status']='complete repository gate passed; replacement inventory closure verified'
excluded=str(p)
for key,filename in [('scope_hashes_before','gate-start-hashes.json'),('scope_hashes_after','gate-end-hashes.json')]:
    receipt[key]={k:v for k,v in json.loads((root/filename).read_text()).items() if k!=excluded}
receipt['commands']=results
receipt['proof_notes']=[
'All 33 required complete-matrix/check commands completed with exit 0; git diff --check is included.',
'Native sampler_runtime_bridge with mixed-source-rehearsal: 210 passed, 0 failed, 0 ignored.',
'The final scope includes CAP-0084 patch replacement and CAP-0251 atomic song reset/factory replacement, with actual owning-session replacement and successor PCM.',
'Default workspace includes real application adapter/coexistence and generic job tests; explicit mixed feature includes actual Native recording and offline job consumers.',
'These are logical job payload/backend bounds, not allocator/RSS or physical device qualification.',
'The receipt itself is excluded from its frozen source hash set. Source was unchanged while all gate commands ran. Final status prose and the retained readonly review transcript were updated afterward and receive the documentation/evidence gate.'
]
p.write_text(json.dumps(receipt,indent=2)+'\n')
def edit(path, old, new):
    p=Path(path);s=p.read_text();assert old in s,(path,old);p.write_text(s.replace(old,new))
edit('plans/v2/phase-10b-completion-frame.md',
'''Status: active. [REV-P10B](reviews/phase-10b-exit-review.md) verifies the
master-plan work and eight gates; inventory closure additionally requires
CAP-0251/CAP-0084 replacement-operation evidence. Stop before 10C–10E.''',
'''Status: complete. Accepted [REV-P10B](reviews/phase-10b-exit-review.md)
verifies all 14 master-plan work items, eight gates and the CAP-0251/CAP-0084
replacement inventory. Stop before 10C–10E.''')
edit('plans/v2/reviews/phase-10b-exit-review.md','| Status | Draft |','| Status | Accepted |')
edit('plans/v2/reviews/phase-10b-exit-review.md',
'''| Canonical mutations and CAP frontend routes | Typed operation implementations plus real adapter conformance; all admitted canonical commits use one owner and history handoff | 10E protocol migration and 11 GUI workflow migration |''',
'''| Canonical mutations and CAP frontend routes | Typed operation implementations plus real adapter conformance; all admitted canonical commits use one owner and history handoff | 10E protocol migration and 11 GUI workflow migration |
| CAP-0084 existing instrument patch replacement | `ReplaceInstrumentPatch` preserves instrument/patch/graph/channel identities, mints fresh children, and refuses dangling references unless explicit companion edits repair them | 10A example content, 10C history behavior, 10E wire adapter and 11 GUI workflow |
| CAP-0251 song replacement | `ResetSong` followed by factories/placements in one atomic edit replaces name, transport and arrangement, clears returns/master chains, preserves project instruments/assets, and refuses an invalid final candidate without effects | 10E `set_song` facade adapter; no new project-open lifetime or 10D codec |''')
count=len(receipt['scope_hashes_before'])
edit('plans/v2/reviews/phase-10b-exit-review.md','32 complete-gate commands plus `git diff --check` passing, with 234 unchanged',f'32 complete-gate commands plus `git diff --check` passing, with {count} unchanged')
edit('plans/v2/reviews/phase-10b-exit-review.md',
'''incorporated here without changing code or the original phase criteria.''',
'''incorporated here without changing the original phase criteria. The
[consistency reread](phase-10b-exit-consistency-review.txt) then identified the
two existing replacement inventory assignments. Their domain implementations
and final evidence received a separate
[independent replacement review](phase-10b-replacement-inventory-review.txt).
The final complete gate includes those implementations.

`patch_replacement_preserves_owner_identities_and_refuses_dangling_references_atomically`,
`song_replacement_publishes_new_arrangement_and_clears_old_bus_chains_as_one_revision`
and `song_replacement_invalid_final_placement_rolls_back_reset_factories_and_identity_allocation`
in [editing cases](../../../crates/synth_project_v2/tests/support/operation_edit_cases.rs)
prove the replacement boundaries. The real compiler/owning-session test
`patch_and_song_replacement_use_real_running_session_retirement_and_successor_pcm`
in [application runtime evidence](../../../crates/synth_project_v2/tests/support/owned_patch_application.rs)
collects the actual old runtime and checks successor PCM before claiming the
new audible revision. Editing and audible revisions remain separately named;
a same-instance compile failure does not falsely claim replacement audio.''')
edit('plans/v2/reviews/phase-10b-exit-review.md',
'''Outcome: Draft. The independent audit and complete gate verify the 14 master-plan
work items and eight exits, but the inventory closure still has two existing
10B assignments to prove: CAP-0251 song replacement and CAP-0084 applying a
patch template to an existing instrument. These are not silently deferred.
Phase 10B remains active until their domain operations and evidence are delivered.
Stop before 10C–10E; none is activated.''',
'''Outcome: Accepted. The independent audit, replacement inventory review and
complete gate verify all 14 master-plan work items, eight exits and both
CAP-0251/CAP-0084 replacement assignments. Phase 10B is complete within the
experimental development boundaries stated above. Stop before 10C–10E; none
is activated.''')
p=Path('plans/v2/NOW.md');s=p.read_text();start=s.index('## Phase 10B — active; replacement inventory closure');end=s.index('## Phase 10A — complete',start)
s=s[:start]+'''## Phase 10B — complete; stopped before 10C–10E

Accepted [REV-P10B](reviews/phase-10b-exit-review.md) closes all 14 master-plan
work items, eight gates and the CAP-0251/CAP-0084 replacement inventory.
The [complete gate receipt](reviews/phase-10b-exit-quality-results.json) records
all 33 checks passing. Independent exit and replacement reviews are retained
with the exit record. Atomic replacement tests cover rollback, fresh identity,
reference refusal, actual runtime retirement and successor PCM.

The Native runtime and concrete render/export/analysis/conversion workers remain
development hosts under `tests/support`; no product runtime/job API is claimed.
The exit record preserves existing first-consumer gates for legacy capture,
CLI companions, frontend job migration and optional abandonment. Prior component
coordination is [archived](archive/phase-10b/coordination-history.md).

**All 10B work is complete. Stop before 10C–10E.** None of those phases is
activated; there is no next implementation action under the current goal.

'''+s[end:];p.write_text(s)
edit('plans/v2/ROADMAP.md','| Application operations and transactions | Active | 10A |','| Application operations and transactions | Complete | 10A |')
edit('plans/v2/ROADMAP.md',
'''[REV-P10B](reviews/phase-10b-exit-review.md) records the verified master-plan
work and gates. Final acceptance remains pending the existing CAP-0251 and
CAP-0084 replacement-operation assignments; these are not deferred to facade
migration.''',
'''Accepted [REV-P10B](reviews/phase-10b-exit-review.md) records all 14 work items,
eight gates and CAP-0251/CAP-0084 replacement-operation closure. The complete
repository gate and independent reviews pass. Stop before 10C–10E; those phases
remain not started.''')
edit('plans/v2/master-plan.md',
'''Final phase acceptance additionally requires the existing CAP-0251/CAP-0084
replacement-operation inventory closure recorded there.''',
'''Accepted phase review also closes the existing CAP-0251/CAP-0084 replacement
inventory with atomic domain operations and actual runtime/PCM witnesses.
Phase 10B is complete; stop before 10C–10E.''')
edit('plans/v2/phase-10b-work.md',
'''The full Phase 10B exit remains pending the replacement-operation inventory
closure in [REV-P10B](reviews/phase-10b-exit-review.md). The frame below
retains the original 10B-1 scope.''',
'''Full Phase 10B is complete under accepted
[REV-P10B](reviews/phase-10b-exit-review.md), including the replacement inventory.
The frame below retains the historical 10B-1 scope.''')
edit('plans/v2/phase-10b-work.md','ADR-0028. Those remain full-phase obligations in the master plan.','ADR-0028. These subsequent obligations are now verified by accepted REV-P10B.')
edit('plans/v2/phase-10b-work.md','read accepted these bounded conclusions. Full Phase 10B remains open.','read accepted these bounded conclusions. This paragraph records the 10B-1\nverification; the full phase subsequently closed under REV-P10B.')
# Disposition the accepted reader's non-blocking observations without expanding
# the feature scope into additional compound-operation or device qualification.
edit('plans/v2/reviews/phase-10b-exit-review.md',
'''collects the actual old runtime and checks successor PCM before claiming the
new audible revision. Editing and audible revisions remain separately named;''',
'''collects the actual old runtime before confirming the new audible revision.
The song case checks the installed session's successor PCM; the patch case
checks the installed receipt/epoch and a fresh offline replay of the compiled
replacement graph against the old graph's PCM and explicit amplifier pan law.
It does not claim a patch-specific installed-session PCM comparison.
Editing and audible revisions remain separately named;''')
edit('plans/v2/reviews/phase-10b-exit-review.md',
'''## APP conformance obligation mapping''',
'''The replacement reader accepted the scope and reported four non-blocking
observations. Their dispositions are:

| Observation | Disposition |
|---|---|
| Patch PCM replay uses a fresh stream rather than `host.audio` after installation | Evidence is named precisely above; the song case supplies the installed-session PCM witness. Additional patch-session PCM comparison is optional, not an exit claim. |
| Earlier creation discarded by patch replacement, or repeated replacements in one atomic edit, yields `InternalFailure` at the creation census | Known diagnostic limitation: these combinations refuse the whole edit without document, allocation or history effects. Supported replacement does not discard children created earlier in that transaction. A more specific `InvalidOperation` diagnostic is optional follow-up. |
| Audit comment still called transport uneditable | Mechanical comment corrected to name the independently audited song header. |
| Legacy `metadata.song_author` survives song replacement | Deliberate metadata scope: this song operation replaces the supplied name and transport, and preserves project credit fields, including the legacy song-author field. It does not claim replacement of all project metadata. |

The final complete receipt below supplies the core and complete gate that the
reader correctly could not infer from the earlier targeted logs. No additional
behavior change was required by this accepted read.

## APP conformance obligation mapping''')
edit('plans/v2/phase-10b-completion-frame.md',
'''This is replacement of a song within its project, not ADR-0035 opening of a new
project lifetime or a 10D file codec.''',
'''Project credit fields, including the legacy `metadata.song_author`, remain
unchanged; this operation does not replace all project metadata. This is
replacement of a song within its project, not ADR-0035 opening of a new project
lifetime or a 10D file codec.''')
edit('plans/v2/phase-10b-completion-frame.md',
'''witness must render successor PCM and collect the old runtime before confirming
its activation token.''',
'''witness must render the owning-session replacement and collect the old runtime
before confirming its activation token. The song case checks installed-session
successor PCM; patch graph PCM is independently replayed and compared under the
explicit amplifier pan law.''')
edit('crates/synth_project_v2/src/authoring/operations/audit.rs',
'''// typed root. Uneditable root fields, transport, tuning, Note/Mod Grids and
// editor project intent must remain identical. No serialization defines this''',
'''// typed root. Song name/transport and editor intent have their own census
// records; other root fields, tuning and Note/Mod Grids must remain identical.
// No serialization defines this''')
p=Path('plans/v2/reviews/phase-10b-exit-quality-results.json');receipt=json.loads(p.read_text())
receipt['proof_notes'].append('After the frozen gate, one Rust audit comment was corrected without changing executable behavior; final status/evidence prose records all four accepted non-blocking review observations. The final documentation/evidence gate and diff check cover these mechanical and reporting updates.')
p.write_text(json.dumps(receipt,indent=2)+'\n')
