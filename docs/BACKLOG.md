# Backlog

Shared multi-AI task ledger. Follow the claim protocol in `docs/AI_WORKFLOW.md`.

## Active & Queued Tasks

| id | title | assignee | status | notes |
| :--- | :--- | :--- | :--- | :--- |
| BL-006 | Split `crates/keepfree-app/src/ui/achievements.rs` (~2.6k LOC) into submodules | - | open | Improve maintainability and add unit tests |

## Completed

| id | title | assignee | status | notes |
| :--- | :--- | :--- | :--- | :--- |
| BL-000 | Initialize low-token multi-AI engineering harness | gemini:harness-init | done | Created `AGENTS.md`, aliases, `docs/*`, `.agents/rules/*`, 4 skills + verify scripts |
| BL-001 | Review and commit untracked v0.2.0 Rust+egui workspace and harness | gemini:native-migration | done | Committed native Rust workspace + harness on `production` (unpushed) |
| BL-002 | Add CI workflow for `cargo clippy` and `cargo test --workspace` | gemini:native-migration | done | Added `.github/workflows/ci.yml` |
| BL-003 | Migrate `.github/workflows/release.yml` to build `keepfree` + `keepfree-login` | gemini:native-migration | done | Builds native Rust binaries and packages zstd-22 AppImage with `keepfree.desktop` |
| BL-004 | Archive or remove legacy v0.1.0 Tauri/React files (`src/`, `src-tauri/`) | gemini:native-migration | done | Removed `src/`, `src-tauri/`, `public/`, Node/Vite/pnpm manifests and updated `README.md`/`.gitignore` |
| BL-005 | Move GOG OAuth tokens from plaintext SQLite `settings` to OS keyring | gemini:audit-hardening | done | Added `secrets.rs` (`keyring` v3) for GOG OAuth + Steam API key with auto-migration & headless fallback |
| BL-007 | Fix `keepfree-core` missing `tokio/fs` feature & `clippy -D warnings` lints | gemini:native-migration | done | Added `tokio/fs` feature; resolved all workspace clippy lints (`backend`, `debug`, `design`, `structure` verify green) |
