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

- 2026-12-29: Completed performance & security audit hardening (`BL-005`): moved GOG OAuth & Steam API key to OS keyring (`secrets.rs`), gated Steam CEF debug flag behind explicit opt-in, pinned `appimagetool` 1.9.1 with SHA-256 + `SHA256SUMS.txt` in release CI, indexed `HeroicGogLibrary::find_owned_id` to O(1), added persistent `CefSession` WebSocket reuse, and offloaded blocking DB/FS work in `worker.rs`.

## Last Handoff

- **AI**: Antigravity (Gemini)
- **Timestamp**: 2026-12-29T20:02:00-04:00
- **Summary**:
  1. Security hardening: OS keyring (`secrets.rs`, `BL-005`), read-only CEF startup check + explicit opt-in/opt-out flag handling, streaming 2 MiB icon cap + 64 MiB cache pruning, bounded HTTP/WS reads & TCP connect timeouts in `cef_client.rs`, host allowlists on `keepfree-login --url` and GOG manifest links, release-only co-located `keepfree-login`, pinned `appimagetool` 1.9.1 + SHA-256 + `SHA256SUMS.txt`.
  2. Performance hardening: O(1) indexed `HeroicGogLibrary::find_owned_id`, persistent `CefSession` WebSocket reuse across achievement scans, `spawn_blocking` offload + 8-permit icon semaphore in `worker.rs`, zero-alloc ASCII case-insensitive title sort, removed unused `egui_extras`.
  3. Verified `cargo clippy --workspace --all-targets -- -D warnings`, all 31 unit tests, and all 4 skill verify scripts.

## Next 3 Actions

1. Review local changes and commit/push `production` when ready (requires explicit user approval).
2. Split `crates/keepfree-app/src/ui/achievements.rs` (~2.6k LOC) into submodules with unit tests (`BL-006`).
3. Consider pinning GitHub Actions in `.github/workflows/{ci,release}.yml` to full commit SHAs.
