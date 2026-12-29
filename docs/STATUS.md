# Project Status

Append-only log. Prune decision/handoff entries older than 30 days. Hard cap: 150 lines.

## Current Focus

- Native Rust + egui v0.2.0 workspace (`crates/keepfree-*`) is now the sole codebase in the repository.
- CI, AppImage release packaging, clippy, and workspace tests are green; ready to push or continue with `BL-005`/`BL-006`.

## Blockers

- None.

## Recent Decisions

- 2026-12-29: Standardized on Rust + egui workspace (`crates/keepfree-app`, `crates/keepfree-core`, `crates/keepfree-login`) as the active stack; legacy Tauri (`src/`, `src-tauri/`) frozen for retirement.
- 2026-12-29: Relocated Rust + egui UI/UX rules from `AGENTS.md` to `.agents/rules/ui-egui.md` so `AGENTS.md` stays <=60 lines.
- 2026-12-29: Adopted 3-line pointer alias files (`CLAUDE.md`, `.cursorrules`, `.clinerules`, `.github/copilot-instructions.md`) pointing to `AGENTS.md` for cross-OS safety.
- 2026-12-29: Selected zero-dependency Python 3 for `.agents/skills/{backend,design,structure,debug}/verify.py`.
- 2026-12-29: Removed legacy v0.1.0 Tauri/React files (`src/`, `src-tauri/`, `public/`, Node/Vite/pnpm manifests), migrated `.github/workflows/release.yml` to native AppImage packaging, added `.github/workflows/ci.yml`, and fixed all workspace clippy lints + `tokio/fs`.

## Last Handoff

- **AI**: Antigravity (Gemini)
- **Timestamp**: 2026-12-29T19:26:00-04:00
- **Summary**:
  1. Fixed `tokio/fs` in `Cargo.toml` and all clippy `-D warnings` lints across `keepfree-core` and `keepfree-app` (`BL-007`).
  2. Added `.github/workflows/ci.yml` (`BL-002`) and migrated `.github/workflows/release.yml` to native `keepfree` + `keepfree-login` AppImage packaging (`BL-003`).
  3. Removed all legacy Tauri/React files (`BL-004`), updated docs/README/.gitignore, verified all 4 skill scripts, and committed the native v0.2.0 workspace locally (`BL-001`; not pushed).

## Next 3 Actions

1. Review local commit and push `production` when ready (requires explicit user approval).
2. Move GOG OAuth tokens from plaintext SQLite `settings` to OS keyring (`BL-005`).
3. Split `crates/keepfree-app/src/ui/achievements.rs` (~2.6k LOC) into submodules with unit tests (`BL-006`).
