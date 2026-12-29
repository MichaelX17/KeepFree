# KeepFree Agent Entry

Single onboarding entry point for all AI agents. Do not scan the repo before reading the files below.

## Stack & Commands

- **Stack**: Rust 2021 workspace v0.2.0 (`crates/keepfree-app` egui/eframe 0.31, `crates/keepfree-core` rusqlite WAL + reqwest/tokio, `crates/keepfree-login` wry 0.55).
- **Test**: `cargo test --workspace`
- **Lint**: `cargo clippy --workspace --all-targets -- -D warnings`
- **Check**: `cargo check --workspace`

## Read Order

1. `docs/STATUS.md` — current focus, blockers, recent decisions, last handoff, next 3 actions.
2. `docs/AI_WORKFLOW.md` — session pickup, backlog claim protocol, handoff rules.
3. `docs/BACKLOG.md` — shared multi-AI task ledger.
4. `docs/ARCHITECTURE_MAP.md` — crate map, data flow, SQLite schema, deps (read only when touching code).

## Rules & Skills

- Safety & token rules: `.agents/rules/project.md` (mandatory).
- Rust + egui UI/UX rules: `.agents/rules/ui-egui.md` (mandatory for UI work).
- Harness skills (load before editing matching area):
  - Backend (`keepfree-core`, `keepfree-login`, SQLite): `.agents/skills/backend/SKILL.md`
  - Design (`keepfree-app` UI, theme, layout): `.agents/skills/design/SKILL.md`
  - Structure (harness docs, budgets, hop checks): `.agents/skills/structure/SKILL.md`
  - Debug (clippy, tests, login helper diagnostics): `.agents/skills/debug/SKILL.md`

## Session End

Before finishing: run relevant `python3 .agents/skills/<skill>/verify.py` + `python3 .agents/skills/structure/verify.py`, update `docs/BACKLOG.md` and `docs/STATUS.md` (`Last Handoff`), and follow the checklist in `docs/AI_WORKFLOW.md`.
