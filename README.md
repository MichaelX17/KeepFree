# KeepFree

KeepFree is a local-first native desktop application written in Rust (`egui` / `eframe`) for tracking Steam-to-GOG DRM-free game migrations. It indexes your Steam library and wishlist, matches titles against the GOG catalog, tracks live GOG and Steam prices/discounts, syncs Steam and GOG achievements, and exports structured migration reports.

## Features

### Multi-Source Library Sync
- **Isolated Webview Sign-In (`keepfree-login`)**: Launches an isolated `wry` webview helper for official Steam and GOG sign-in so the main `keepfree` binary stays lightweight and WebKit-free.
- **Steam Profile, Wishlist & Local CEF/VDF**: Supports Steam Web API keys, public profile URLs/SteamID64, local Steam CEF debugging, and offline local Steam VDF files (`config/loginusers.vdf`, `appcache/packageinfo.vdf`, `appcache/appinfo.vdf`).
- **GOG OAuth, Wishlist & Heroic Detection**: Supports GOG OAuth, public GOG profiles/wishlists, and local Heroic Games Launcher library detection.
- **Paste Import**: Supports pasting Markdown-formatted Steam game links (with optional playtime lines) for private profiles or offline workflows.

### Automated GOG Catalog Matching & Manual Overrides
- **Title Normalization & Year Guard**: Strips trademark symbols, punctuation, and edition/remaster/bundle suffixes, while rejecting false-positive remake-vs-original mismatches.
- **Match Classification**: Categorizes each title as `Exact`, `EditionOrBundle`, `NeedsReview`, or `Unavailable`.
- **Persistent Manual Overrides**: Override match status, assign a direct GOG store URL, toggle `Owned on GOG`, or mark a game as `Skipped`. Overrides persist across library syncs.

### Analytics, Achievements & Report Export
- **Analytics Overview**: Tracks migration progress, GOG store coverage, estimated GOG purchase cost, active discount savings, and multi-currency formatting.
- **Achievement Tracking**: Scans and displays Steam and GOG achievement progress per game.
- **Report Export**: Export indexed libraries to Plain Text (`.txt`), CSV (`.csv`, sanitized against formula injection), or JSON (`.json`).

### Themes & Local-First Storage
- **Built-In Presets & Custom Theme Builder**: Dark and light presets plus full custom color palette configuration with contrast checking.
- **SQLite WAL Storage**: Persists indexed games, overrides, achievements, and settings locally in a bundled SQLite database (`keepfree.db`).

## Workspace Structure

```text
.
├── Cargo.toml                  # Rust workspace manifest (v0.2.0)
├── crates/
│   ├── keepfree-core/          # Domain logic, SQLite WAL DB, Steam/GOG clients, matcher, export
│   ├── keepfree-app/           # Native desktop GUI (eframe/egui 0.31) + custom theme engine
│   └── keepfree-login/         # Isolated wry webview OAuth/login helper binary
└── .github/workflows/          # CI (clippy/test) and Linux AppImage release workflows
```

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain, edition 2021)
- On Linux: GTK 3, WebKit2GTK 4.1 (for `keepfree-login`), and standard X11/Wayland/OpenGL dev libraries (`libgtk-3-dev`, `libwebkit2gtk-4.1-dev`, `libxkbcommon-dev`, `libwayland-dev`, `libgl-dev`, `libx11-dev`, `libxcb-shape0-dev`, `libxcb-xfixes0-dev`).

## Getting Started

```bash
# Build all workspace binaries (keepfree + keepfree-login)
cargo build --workspace

# Run KeepFree in development mode
cargo run -p keepfree

# Run lints and tests
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Build optimized release binaries
cargo build --release --workspace
```

> Note: Keep `keepfree-login` co-located next to `keepfree` (or in a `helpers/` subfolder or on `PATH`) for built-in webview sign-in.
