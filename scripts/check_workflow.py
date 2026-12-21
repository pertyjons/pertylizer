"""Check the shared agent instructions, workflow links and plan headers."""

import re
import sys
from pathlib import Path

from scripts import check_v2_docs as docs


def check_instructions(folder: Path, errors: list[str]) -> Path | None:
    canonical = folder / "CLAUDE.md"
    valid = canonical.is_file() and not canonical.is_symlink()
    if not valid:
        errors.append(f"{canonical}: expected a regular instruction file")
    for name in ("AGENTS.md", "GEMINI.md"):
        path = folder / name
        if not path.is_symlink() or path.readlink() != Path("CLAUDE.md"):
            errors.append(f"{path}: expected a relative symlink to CLAUDE.md")
    return canonical if valid else None


def has_status(text: str) -> bool:
    header = "\n".join(docs.markdown_without_fenced_code(text).splitlines()[:12])
    return bool(re.search(
        r"^(?:[>-] )?\*\*Status:\*\*[ \t]+\w|^## Status\n\s*\w",
        header, re.MULTILINE,
    ))


def main() -> int:
    root = docs.REPO_ROOT
    errors = []
    folders = {root}
    for name in ("CLAUDE.md", "AGENTS.md", "GEMINI.md"):
        folders.update(path.parent for path in root.glob(f"crates/*/{name}"))
    sources = []
    for folder in sorted(folders):
        guide = check_instructions(folder, errors)
        if guide is None:
            continue
        sources.append(guide)
        if folder == root and guide.stat().st_size > 16 * 1024:
            errors.append("Root instructions exceed 16 KiB. Move details to the relevant guide.")

    sources.extend(sorted(root.glob("docs/workflow/*.md")))
    sources.append(root / "plans/README.md")
    docs.check_document_links(sources, errors)
    for plan in sorted(root.glob("plans/*.md")):
        if plan.name not in {"README.md", "TODO.md"} and not has_status(plan.read_text(encoding="utf-8")):
            errors.append(f"{plan}: missing status in the plan header")
    for error in errors:
        print(error, file=sys.stderr)
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main())
