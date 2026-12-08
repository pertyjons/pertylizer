# Invoking Claude Code as an independent reader

`CLAUDE.md` decides who may review a change. When the author is Codex or
Gemini CLI and the reader is Claude Code, invoke it exactly like this:

```bash
set -o pipefail
{ set -e
  git status --short --untracked-files=all
  printf '\n=== staged ===\n';   git diff --cached
  printf '\n=== unstaged ===\n'; git diff
} | claude -p \
  "Review this uncommitted change against CLAUDE.md's invariants. The status
   block lists untracked files; open them yourself. Report defects only. Do
   not fix anything." \
  --tools "Read,Grep,Glob" --disable-slash-commands \
  --strict-mcp-config --mcp-config '{"mcpServers":{}}'
```

Check the exit status. Five details are load-bearing:

- **Staged and unstaged go separately.** `git diff` alone omits the index, and
  `git diff HEAD` alone can render as empty when a staged edit is changed back
  in the worktree — the commit would then be reviewed without its own content.
  Emitting both is the same rule `CLAUDE.md` already applies before a commit. The
  status block with `--untracked-files=all` covers the third case, new files,
  which no diff carries.
- **MCP is switched off.** `--tools` restricts only the built-in set; the
  servers in `.mcp.json` still load, and `.claude/settings.local.json`
  preapproves mutating `synth` calls such as `save_project`. `--strict-mcp-config`
  with an empty `--mcp-config` is what removes them. Verified: the reader then
  reports no `mcp__` tool at all.
- **The allowlist omits the shell.** `Bash` is not read-only here:
  `.claude/settings.local.json` preauthorizes `git add` and `git commit`, so a
  reader holding `Bash` can write. `Read`, `Grep` and `Glob` are enough to open
  the untracked files the status block names.
- **No `--permission-mode plan`.** The reader then needs a tool the allowlist
  withholds and cannot finish. The allowlist is already the write barrier, and
  omitting the subagent tool is what enforces `CLAUDE.md`'s no-delegation clause.
- **`set -o pipefail` and `set -e`.** Without both, a failure while collecting
  the change set is masked by the reader's own success, and an empty or partial
  review passes the gate. Measured: the guarded pipeline exits non-zero when
  collection fails and zero when it succeeds.
