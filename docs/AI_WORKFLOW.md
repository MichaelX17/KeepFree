# AI Workflow

Protocol for low-token, multi-AI-safe execution. Hard cap: 120 lines.

## Session Start

1. Read `AGENTS.md` (already loaded by entry alias).
2. Read `docs/STATUS.md` and `docs/BACKLOG.md`.
3. Read `docs/ARCHITECTURE_MAP.md` only if modifying code; read specific source files only when editing them.
4. Load `.agents/rules/project.md` (always) and `.agents/rules/ui-egui.md` (if touching `keepfree-app`).
5. Load the matching skill in `.agents/skills/{backend,design,structure,debug}/SKILL.md`.

## Claiming Backlog Work

`docs/BACKLOG.md` columns: `id | title | assignee | status | notes` (`status`: `open`, `in_progress`, `blocked`, `done`).

1. **Sync first**: Check `git status` and read `docs/BACKLOG.md` before claiming.
2. **Claim atomically**: Edit only the single target row — set `assignee` to `<ai-name>:<short-session-or-branch>` (e.g. `gemini:ci-gate`) and `status` to `in_progress`. Do not modify other rows.
3. **No hijacking**: Never edit a row with `status = in_progress` owned by another AI unless the user explicitly reassigns it or its handoff timestamp is >24h stale and confirmed with the user.
4. **Scope isolation**: Concurrent AIs must work on distinct `BACKLOG.md` IDs and disjoint files/branches; shared doc edits (`STATUS.md`, `BACKLOG.md`) must be append/row-scoped only.
5. **Release on exit**: Set `status = done` when complete (keep `assignee` for audit). If pausing or blocked, set `status = open` or `blocked`, reset `assignee` to `-`, and record why in `notes`.

## Updating STATUS.md

- Update `docs/STATUS.md` at session end and after any major architectural decision or blocker change.
- Append new dated entries to `Recent Decisions` (keep max 10; prune entries >30 days old).
- Keep total file size <=150 lines. Never paste raw diffs or code blocks.

## Session Handoff

Before ending every session:

1. Run relevant skill verify script(s): `python3 .agents/skills/<skill>/verify.py`.
2. Run structure check: `python3 .agents/skills/structure/verify.py`.
3. Update `docs/BACKLOG.md` row status/assignee/notes.
4. Update `docs/STATUS.md` (`Current Focus`, `Blockers`, `Recent Decisions`, `Next 3 Actions`, and `Last Handoff` with AI name + ISO-8601 timestamp + 3-line summary).
5. Update `docs/ARCHITECTURE_MAP.md` only if crates, modules, DB tables, or deps changed.
6. Leave `git status` clean or list exact uncommitted files in `Last Handoff`.
