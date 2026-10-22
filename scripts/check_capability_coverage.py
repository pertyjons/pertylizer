#!/usr/bin/env python3
"""Compare registered V1 capability names with their stable CAP ledger rows.

This is a census guard, not a reachability or migration verdict. Its deliberately
bounded surfaces are MCP tools, engine command/event payload variants, ModuleType,
built-in patch exports, group templates and the application/dialog/welcome enums.
Other GUI actions, public exports, file/protocol surfaces and jobs still require
the source audit. No expected total can hide a newly registered item.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LEDGER = Path("plans/v2/inventories/capabilities.md")
ENUMS = {
    "EngineCommand": "crates/synth_engine/src/commands.rs",
    "EngineEvent": "crates/synth_engine/src/commands.rs",
    "InstrumentParam": "crates/synth_engine/src/commands.rs",
    "NoteEvent": "crates/synth_engine/src/commands.rs",
    "ModuleType": "crates/synth_core/src/params/mod.rs",
    "AppShortcut": "crates/pertylizer/src/gui/shortcuts.rs",
    "FileDialogMode": "crates/pertylizer/src/gui/dialogs.rs",
    "WelcomeAction": "crates/pertylizer/src/gui/welcome_view.rs",
    "AppView": "crates/pertylizer/src/gui/app/state.rs",
}


def tokens(source: str) -> list[str]:
    """Lex names/punctuation while keeping literals opaque and comments absent.

    Handles nested block comments, escaped quoted literals and raw strings.
    Lifetimes are punctuation plus a name, not mistaken for a character literal.
    Unsupported unterminated input fails rather than silently dropping a surface.
    """
    result = []
    pos = 0
    while pos < len(source):
        if source[pos].isspace():
            pos += 1
        elif source.startswith("//", pos):
            end = source.find("\n", pos)
            pos = len(source) if end < 0 else end + 1
        elif source.startswith("/*", pos):
            depth = 1
            pos += 2
            while depth and pos < len(source):
                if source.startswith("/*", pos):
                    depth += 1
                    pos += 2
                elif source.startswith("*/", pos):
                    depth -= 1
                    pos += 2
                else:
                    pos += 1
            if depth:
                raise ValueError("unterminated block comment")
        elif match := re.match(r'(?:br|r)(#*)"', source[pos:]):
            ending = '"' + match[1]
            end = source.find(ending, pos + len(match[0]))
            if end < 0:
                raise ValueError("unterminated raw string")
            result.append("<literal>")
            pos = end + len(ending)
        elif source[pos] == '"':
            pos += 1
            while pos < len(source) and source[pos] != '"':
                pos += 2 if source[pos] == "\\" else 1
            if pos >= len(source):
                raise ValueError("unterminated string")
            result.append("<literal>")
            pos += 1
        elif match := re.match(r"'(?:\\(?:u\{[0-9a-fA-F]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])'", source[pos:]):
            result.append("<literal>")
            pos += len(match[0])
        elif match := re.match(r"[A-Za-z_][A-Za-z_0-9]*", source[pos:]):
            result.append(match[0])
            pos += len(match[0])
        else:
            result.append(source[pos])
            pos += 1
    return result


def matching(items: list[str], start: int) -> int:
    pairs = {"(": ")", "[": "]", "{": "}"}
    stack = [pairs[items[start]]]
    for pos in range(start + 1, len(items)):
        item = items[pos]
        if item in pairs:
            stack.append(pairs[item])
        elif item in pairs.values():
            if item != stack.pop():
                raise ValueError("unbalanced Rust delimiters")
            if not stack:
                return pos
    raise ValueError("unclosed Rust delimiter")


def enum_variants(source: str, name: str) -> list[str]:
    items = tokens(source)
    declarations = [i for i in range(len(items) - 2)
                    if items[i:i + 3] == ["enum", name, "{"]]
    if len(declarations) != 1:
        raise ValueError(f"expected one enum {name}, found {len(declarations)}")
    start = declarations[0] + 2
    end = matching(items, start)
    result = []
    pos = start + 1
    expect_name = True
    while pos < end:
        item = items[pos]
        if item == "#" and items[pos + 1] == "[":
            pos = matching(items, pos + 1) + 1
            continue
        if expect_name:
            if not re.fullmatch(r"[A-Za-z_]\w*", item):
                raise ValueError(f"{name}: expected variant, got {item}")
            result.append(f"{name}::{item}")
            expect_name = False
        elif item in {"(", "[", "{"}:
            pos = matching(items, pos)
        elif item == ",":
            expect_name = True
        pos += 1
    if len(result) != len(set(result)):
        raise ValueError(f"{name}: duplicate variants")
    return result


def mcp_tools(source: str) -> list[tuple[str, str]]:
    items = tokens(source)
    result = []
    pos = 0
    while pos < len(items) - 3:
        if items[pos:pos + 4] != ["#", "[", "tool", "("]:
            pos += 1
            continue
        end = matching(items, pos + 1)
        attribute = items[pos:end + 1]
        if any(attribute[i:i + 2] == ["name", "="]
               for i in range(len(attribute) - 1)):
            raise ValueError("explicit MCP tool name override needs a census extractor review")
        behaviors = []
        for key, value, label in (("read_only_hint", "true", "read"),
                                  ("destructive_hint", "false", "mutating"),
                                  ("destructive_hint", "true", "destructive")):
            if any(attribute[i:i + 3] == [key, "=", value]
                   for i in range(len(attribute) - 2)):
                behaviors.append(label)
        if len(behaviors) != 1:
            raise ValueError("MCP tool needs exactly one reviewed behavior annotation")
        pos = end + 1
        while pos < len(items) and items[pos] != "fn":
            if items[pos] in {";", "{", "}"}:
                raise ValueError("tool annotation is not attached to a function")
            pos += 1
        if pos + 1 >= len(items):
            raise ValueError("missing tool function")
        result.append((items[pos + 1], behaviors[0]))
        pos += 2
    return result


def registered(root: Path) -> dict[str, tuple[str, str]]:
    result = {}

    def add(key: str, path: str, behavior: str = "") -> None:
        if key in result:
            raise ValueError(f"duplicate source registration: {key}")
        result[key] = (path, behavior)

    for name, path in ENUMS.items():
        for key in enum_variants((root / path).read_text(), name):
            add(key, path)
    for file in sorted((root / "crates/synth_mcp/src").rglob("*.rs")):
        for key, behavior in mcp_tools(file.read_text()):
            add(f"mcp::{key}", str(file.relative_to(root)), behavior)
    patches = "crates/pertylizer/src/patches/mod.rs"
    for key in re.findall(r"(?m)^pub use \w+::(patch_\w+);", (root / patches).read_text()):
        add(key, patches)
    templates = "crates/pertylizer/src/group_templates/mod.rs"
    for key in re.findall(r"\b(\w+)::template\(\)", (root / templates).read_text()):
        add(f"template::{key}", templates)
    return result


def ledger_registrations(ledger: str) -> dict[str, tuple[str, str, str]]:
    """Only explicit census keys in ledger cells define source registrations."""
    result = {}
    in_table = False
    for line in ledger.splitlines():
        if not line.startswith("|"):
            in_table = False
            continue
        cells = [c.strip() for c in re.split(r"(?<!\\)\|", line)[1:-1]]
        if cells[0] == "ID":
            in_table = True
            continue
        if not in_table or not re.fullmatch(r"CAP-\d{4}", cells[0]):
            continue
        keys = re.findall(r"`((?:EngineCommand|EngineEvent|InstrumentParam|NoteEvent|ModuleType|"
                          r"AppShortcut|FileDialogMode|WelcomeAction|AppView|template)::\w+|patch_\w+)`", cells[2])
        if len(cells) == 9 and cells[1] == "MCP" and cells[2].startswith("`"):
            keys.append("mcp::" + cells[2].strip("`"))
        for key in keys:
            if key in result:
                raise ValueError(f"duplicate ledger registration {key}: {result[key][0]}, {cells[0]}")
            behavior = cells[4] if key.startswith("mcp::") else ""
            result[key] = (cells[0], behavior, cells[-1])
    return result


def check(source: dict, ledger: dict) -> list[str]:
    errors = [f"uncovered registration: {key} ({source[key][0]})"
              for key in sorted(source.keys() - ledger.keys())]
    errors += [f"stale registration: {key} ({ledger[key][0]})"
               for key in sorted(ledger.keys() - source.keys())]
    for key in sorted(source.keys() & ledger.keys()):
        if source[key][1] != ledger[key][1]:
            errors.append(f"behavior mismatch: {key} ({ledger[key][0]})")
    return errors


def main() -> int:
    try:
        source = registered(ROOT)
        ledger = ledger_registrations((ROOT / LEDGER).read_text())
        errors = check(source, ledger)
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        return 1
    for error in errors:
        print(error, file=sys.stderr)
    from collections import Counter
    counts = Counter(key.split("::")[0] if "::" in key else "patch" for key in source)
    print("Registered census: " + ", ".join(f"{key}={count}" for key, count in sorted(counts.items())))
    states = Counter(row[2] for row in ledger.values())
    print("Ledger states in this census: " + ", ".join(f"{key}={count}" for key, count in sorted(states.items())))
    print("This census does not establish complete GUI/export/protocol reachability or V2 migration.")
    return bool(errors)


if __name__ == "__main__":
    sys.exit(main())
