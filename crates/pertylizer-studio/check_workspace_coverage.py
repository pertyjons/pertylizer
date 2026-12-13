"""Check the Studio plan's GUI inventory ranges without claiming feature parity."""

import re
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
LEDGER = HERE.parents[1] / "plans/v2/inventories/capabilities.md"
PLAN = HERE / "workspace-plan.md"


def check(ledger: str, plan: str) -> Counter[str]:
    entries = re.findall(
        r"^\| (CAP-\d+) \| (GUI(?: action| route| workflow)?) \|", ledger, re.M
    )
    expected = Counter(key for key, _ in entries)
    mapped = Counter()
    for start, end in re.findall(r"^\| CAP-(\d+)(?:–(\d+))? \|", plan, re.M):
        first, last = int(start), int(end or start)
        if last < first:
            raise ValueError(f"Reversed range {start}–{end}")
        mapped.update(f"CAP-{number:04d}" for number in range(first, last + 1))
    if not expected or expected != mapped or any(n != 1 for n in mapped.values()):
        raise ValueError(
            f"Missing {expected - mapped}, extra {mapped - expected}, "
            f"duplicates {[key for key, count in mapped.items() if count > 1]}"
        )
    return Counter(kind for _, kind in entries)


if __name__ == "__main__":
    counts = check(LEDGER.read_text(encoding="utf-8"), PLAN.read_text(encoding="utf-8"))
    print(f"{sum(counts.values())} GUI IDs mapped once. {dict(counts)}")
