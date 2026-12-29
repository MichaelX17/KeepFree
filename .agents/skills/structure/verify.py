#!/usr/bin/env python3
import collections
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]

BUDGETS = {
    "AGENTS.md": 60,
    "CLAUDE.md": 5,
    ".cursorrules": 5,
    ".clinerules": 5,
    ".github/copilot-instructions.md": 5,
    "docs/STATUS.md": 150,
    "docs/ARCHITECTURE_MAP.md": 200,
    "docs/AI_WORKFLOW.md": 120,
    "docs/BACKLOG.md": 150,
    ".agents/rules/project.md": 80,
    ".agents/rules/ui-egui.md": 95,
    ".agents/skills/backend/SKILL.md": 50,
    ".agents/skills/design/SKILL.md": 50,
    ".agents/skills/structure/SKILL.md": 50,
    ".agents/skills/debug/SKILL.md": 50,
}

HEADINGS = {
    "docs/STATUS.md": ["## Current Focus", "## Blockers", "## Recent Decisions", "## Last Handoff", "## Next 3 Actions"],
    "docs/ARCHITECTURE_MAP.md": ["## Workspace Crates", "## Data Flow", "## SQLite Schema", "## External Dependencies"],
    "docs/AI_WORKFLOW.md": ["## Session Start", "## Claiming Backlog Work", "## Updating STATUS.md", "## Session Handoff"],
    "docs/BACKLOG.md": ["## Active & Queued Tasks", "## Completed"],
    ".agents/rules/project.md": ["## Production Safety", "## Token Rules"],
}

ALIASES = ["CLAUDE.md", ".cursorrules", ".clinerules", ".github/copilot-instructions.md"]
REACH_TARGETS = [
    "docs/STATUS.md",
    "docs/ARCHITECTURE_MAP.md",
    "docs/AI_WORKFLOW.md",
    "docs/BACKLOG.md",
    ".agents/rules/project.md",
    ".agents/rules/ui-egui.md",
    ".agents/skills/backend/SKILL.md",
    ".agents/skills/design/SKILL.md",
    ".agents/skills/structure/SKILL.md",
    ".agents/skills/debug/SKILL.md",
]
PATH_RE = re.compile(r"`((?:docs|\.agents)/[A-Za-z0-9_./-]+\.md|AGENTS\.md)`")


def fail(msg: str) -> None:
    print(f"FAIL: {msg}", file=sys.stderr)
    sys.exit(1)


def bfs_hops(start: str) -> dict[str, int]:
    dist = {start: 0}
    q = collections.deque([start])
    while q:
        cur = q.popleft()
        p = ROOT / cur
        if not p.is_file():
            continue
        for ref in PATH_RE.findall(p.read_text(encoding="utf-8")):
            if ref not in dist and (ROOT / ref).is_file():
                dist[ref] = dist[cur] + 1
                q.append(ref)
    return dist


def main() -> None:
    for rel, limit in BUDGETS.items():
        p = ROOT / rel
        if not p.is_file():
            fail(f"missing {rel}")
        lines = p.read_text(encoding="utf-8").splitlines()
        if len(lines) > limit:
            fail(f"{rel} has {len(lines)} lines (budget <= {limit})")

    for rel, reqs in HEADINGS.items():
        text = (ROOT / rel).read_text(encoding="utf-8")
        for h in reqs:
            if h not in text:
                fail(f"{rel} missing heading '{h}'")

    for alias in ALIASES:
        if "AGENTS.md" not in (ROOT / alias).read_text(encoding="utf-8"):
            fail(f"alias {alias} does not point to AGENTS.md")

    hops = bfs_hops("AGENTS.md")
    for target in REACH_TARGETS:
        if target not in hops or hops[target] > 3:
            fail(f"{target} unreachable in <=3 hops from AGENTS.md (got {hops.get(target)})")
        if target.endswith("/SKILL.md"):
            text = (ROOT / target).read_text(encoding="utf-8")
            if not re.match(r"^---\nname:\s+\S+\ndescription:\s+.+\n---\n", text):
                fail(f"{target} missing valid YAML frontmatter (name + description)")

    print("OK: structure checks passed (budgets, headings, aliases, <=3 hops)")


if __name__ == "__main__":
    main()
