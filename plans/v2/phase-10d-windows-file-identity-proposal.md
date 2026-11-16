# Phase 10D Windows file identity dependency proposal

Status: Approved by the maintainer on 2026-11-11 and applied. Full Linux gate and Windows library cross-check pass; Windows runtime verification remains pending.

The draft native file adapter uses Unix device/inode identity, but before this change it
refused comparisons between distinct existing paths on other platforms. On
Windows this prevented opening a second existing document and exporting onto an
existing distinct file. Canonical paths alone cannot detect hard-link aliases.

The approval covers one Windows-only normal dependency edge from pertylizer to same-file
1.0.6, using its safe is_same_file API. The exact manifest and adapter edits are
in the [approved patch](reviews/phase-10d-windows-file-identity-proposal.patch).
The implementation keeps both Windows file handles open during comparison.
I/O errors remain refusals. The library documents possible false positives on
some Windows filesystems; those conservatively refuse a destination rather
than allowing an alias. No authored unsafe code or persisted-format change is
introduced. Unix behavior and dependencies remain unchanged.

Cargo.lock already contains same-file 1.0.6 and winapi-util 0.1.11 (using
windows-sys 0.52.0), but before this change same-file was absent from the application's Windows
normal/build graph. Existing lockfile presence does not authorize this new
shipping edge. The repository's AGENTS.md explicitly excludes shipping
dependency edges from standing API-break approval; the previous approved
application/model and archive edges do not include this one. Reuse the locked
versions and inspect the resulting graph before qualification.

Acceptance requires independent review, the complete repository gate, and
Windows-target validation of distinct existing files, hard-link aliases and
I/O refusals. A false negative for two aliases blocks acceptance. The available
host runs Linux; a Windows Rust target is installed for cross-checking, but
Linux tests and cross-compilation do not qualify Windows runtime behavior. This proposal fixes identity comparison only: it
does not qualify Windows parent-directory synchronization or claim Windows
native Save support. That platform's durable writer remains a separate
qualification obligation before GUI cutover.


The [identity check receipt](reviews/phase-10d-windows-file-identity-checks.txt)
records the resolved dependency graph and platform limits. The
[complete Linux gate receipt](reviews/phase-10d-application-file-service-quality-result.txt)
records all 32 passing commands and the review waiver for the later
missing-path repair. No locked package version was changed by this edge.
