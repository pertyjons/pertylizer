# Pertylizer Studio

These instructions add to the repository's root `CLAUDE.md` for work under this
directory. `AGENTS.md` and `GEMINI.md` here are the same file.

## pert-ui wishlist

Record concrete pert-ui bugs, missing capabilities and improvements in
`WISHLIST.md` at the root of the pert-ui checkout used by Studio (normally
`../pert-ui` beside the Pertylizer checkout). This file is local to that
checkout and ignored by Git. If working in a temporary clone, use the known
development checkout. If it cannot be located, or the session is read-only,
report the finding to the user. Create the wishlist file when first needed
inside an existing pert-ui checkout.

- Write new requests in English. Include the requester, request date (YYYY-MM-DD)
  and status `Open`. Describe the task, what happened, its impact, the desired
  behavior and an observable check. Include reproduction steps for bugs.
- When revisiting the workflow, check unresolved requests for implementations
  or further fixes. Record the implementation reference and mark such entries
  `Implemented, awaiting verification`.
- Run the request's check in the original workflow. Append the date, tester,
  observed result, reliability and fit. Mark the entry `Verified` when the
  check passes and the result meets the workflow need. Otherwise use
  `Needs follow-up` and describe what remains.
- Append follow-ups to the original entry. Preserve its history and leave
  unknown requester or date details in older entries unspecified.
