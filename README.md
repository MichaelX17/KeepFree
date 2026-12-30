<div align="center">

<img src="crates/keepfree-app/assets/app-logo.png" alt="KeepFree Logo" width="96" height="96" />

# KeepFree

**Local-First Steam to GOG DRM-Free Migration Tracker**

[![Rust](https://img.shields.io/badge/Rust-2021-1c202b?style=flat-square&labelColor=0e1015&color=3b82f6)](https://www.rust-lang.org/)
[![UI](https://img.shields.io/badge/GUI-egui%20%2F%20eframe%200.31-1c202b?style=flat-square&labelColor=0e1015&color=06b6d4)](https://github.com/emilk/egui)
[![Version](https://img.shields.io/badge/Version-0.2.0-1c202b?style=flat-square&labelColor=0e1015&color=8b5cf6)](Cargo.toml)
[![License](https://img.shields.io/badge/License-GPL--3.0--only-1c202b?style=flat-square&labelColor=0e1015&color=10b981)](Cargo.toml)

A native Rust desktop application for indexing your Steam library and wishlist, matching titles against the GOG catalog, tracking live store prices and discounts, syncing Steam and GOG achievements, and exporting structured DRM-free migration reports.

[Features](#features) · [Architecture](#architecture) · [Security & Privacy](#security--privacy) · [Getting Started](#getting-started) · [Keyboard Shortcuts](#keyboard-shortcuts)

</div>

---

## Overview

KeepFree is built to run natively with minimal memory overhead and zero cloud backend. All library data, manual overrides, and achievement records live locally in a bundled SQLite WAL database, while credentials are stored in your operating system's keyring. To keep the primary UI binary free of browser-engine bloat, interactive Steam and GOG sign-in flows are isolated in a standalone helper executable (`keepfree-login`) that exits immediately after returning credentials.

---

## Features

### Multi-Source Library Sync

| Source | Capabilities | Works on Private Profiles |
| :--- | :--- | :--- |
| **GOG OAuth** (`keepfree-login` / code paste) | Full owned GOG library, private GOG wishlist, and GOG achievements | Yes |
| **Steam Web Session** (`keepfree-login`) | Owned AppIDs and private Steam wishlist via `dynamicstore/userdata/` | Yes |
| **Local Steam Client (CEF)** *(opt-in)* | Owned games, exact playtime, and achievements directly from a running Steam client | Yes |
| **Local Steam VDF Files** | Streaming parser for `loginusers.vdf`, `packageinfo.vdf`, and `appinfo.vdf` (v27/v28/v29) | Yes |
| **Steam Web API & Public Profile** | Owned games, wishlist, and achievements via SteamID64 / vanity URL + optional API key | Public / API key |
| **Heronite / Heroic Cache** | Auto-detects local `gog_library.json` caches (native and Flatpak) | Yes |
| **Paste Import** | Parses pasted Markdown Steam links and optional playtime lines | Yes |

### Automated GOG Matching & Persistent Overrides

- **Title Normalization & Edition Stripping**: Normalizes trademarks, punctuation, and smart quotes while stripping edition, remaster, GOTY, and bundle suffixes to locate base equivalents.
- **Remake vs. Classic Year Guard**: Compares Steam and GOG release years to prevent false matches between modern remakes and classic originals (e.g., Resident Evil 2 2019 vs. 1998, Dead Space 2023 vs. 2008).
- **Four-Tier Classification**: Categorizes each title as `Exact`, `EditionOrBundle`, `NeedsReview`, or `Unavailable`, with direct slug HEAD fallback when catalog search misses.
- **Persistent Overrides**: Manually override match status, attach a verified `https://*.gog.com` URL, toggle `Owned on GOG`, or mark titles as `Skipped` without losing changes across future syncs.

### Pricing, Achievements & Exports

- **Dual-Store Deal Tracking**: Tracks live GOG and Steam base/final prices, discount percentages, regional Steam currencies, estimated remaining GOG purchase cost, and active sale savings.
- **Steam & GOG Achievements**: Per-game achievement dashboards with rarity tiers, hidden-achievement reveal toggles, local disk icon caching (64 MiB LRU cap), and persistent WebSocket batch scanning for Steam CEF.
- **Structured Reports**: Export your full catalog to Plain Text (`.txt`), formula-sanitized CSV (`.csv`), or pretty-printed JSON (`.json`).
- **Custom Theme Engine**: Ships with curated dark and light presets (Midnight Neon, Obsidian, Slate, Daylight, and more), a live palette builder with WCAG contrast checks, and bundled Plus Jakarta Sans + JetBrains Mono typography.

---

## Architecture

KeepFree is organized as a three-crate Rust 2021 workspace:

```text
Game_Library_Sorter/
├── Cargo.toml                  # Workspace manifest & release profile (opt-level = "z", LTO thin)
├── crates/
│   ├── keepfree-core/          # Domain models, SQLite WAL DB, OS keyring, Steam/GOG clients, matcher, exports
│   ├── keepfree-app/           # Native egui/eframe 0.31 GUI, async Tokio worker, custom theme engine
│   └── keepfree-login/         # Isolated wry 0.55 webview helper (WebKitGTK on Linux, WebView2 on Windows)
├── docs/                       # Architecture map, status log, workflow, and task ledger
└── .github/workflows/          # CI (check, clippy -D warnings, test) & Linux AppImage release pipeline
```

### Runtime Data Flow

```text
keepfree-app (egui UI)
    │  dispatches WorkerCommand
    ▼
BackgroundWorker (Tokio runtime + spawn_blocking + icon Semaphore)
    │  calls async/blocking domain services
    ▼
keepfree-core (KeepFreeService)
    ├── Steam / GOG HTTP clients (reqwest + rustls-tls)
    ├── Local Steam CEF WebSocket / streaming VDF / Heroic JSON readers
    ├── keepfree-login subprocess (isolated incognito webview, exits on completion)
    ├── Title & year-guard matcher + O(1) indexed GOG ownership lookup
    └── SQLite WAL (keepfree.db) + OS Keyring (secrets.rs)
```

---

## Security & Privacy

- **OS Keyring Credential Storage**: GOG OAuth tokens and Steam Web API keys are stored in the platform keyring (Linux Secret Service, Windows Credential Manager, macOS Keychain) via `keyring`, with automatic migration from legacy SQLite entries and `0600`/`0700` file/directory permissions on Unix.
- **Explicit CEF Opt-In**: Passive startup checks are strictly read-only. Enabling `Local Steam Client` in Settings writes `.cef-enable-remote-debugging`; disabling it removes the flag file.
- **Strict URL, Path & Payload Guards**: External store links, achievement icon CDNs, GOG build manifests, and `keepfree-login --url` inputs are restricted to allowlisted HTTPS Steam/GOG domains. Local file reads and exports reject `..` traversal and sensitive directories (`.ssh`, `.gnupg`, `.aws`, `.kube`, `.config`, `.mozilla`).
- **Bounded I/O & Safe Exports**: Achievement icon downloads enforce a streaming 2 MiB limit, local CEF HTTP/WebSocket frames enforce strict size caps and TCP connect timeouts, and CSV exports neutralize spreadsheet formula injection.
- **Verified Release Packaging**: Linux AppImage releases verify a pinned `appimagetool` (`1.9.1`) SHA-256 digest before execution, compress payloads with `zstd` level 22, and publish `SHA256SUMS.txt`.

---

## Getting Started

### Prerequisites

- **Rust**: Stable toolchain (edition 2021) — [rustup.rs](https://rustup.rs/)
- **Linux system libraries**:
  ```bash
  sudo apt-get install -y \
    pkg-config \
    libdbus-1-dev \
    libgtk-3-dev \
    libwebkit2gtk-4.1-dev \
    libxkbcommon-dev \
    libwayland-dev \
    libgl-dev \
    libx11-dev \
    libxcb-shape0-dev \
    libxcb-xfixes0-dev
  ```
- **Windows**: Microsoft Edge WebView2 Runtime (required only for the optional `keepfree-login` webview window; browser paste fallback works without it).

### Build & Run

```bash
# Build both keepfree and keepfree-login
cargo build --workspace

# Run KeepFree in development mode
cargo run -p keepfree

# Build optimized release binaries
cargo build --release --workspace
```

> **Note on `keepfree-login`**: In release builds, `keepfree` looks for `keepfree-login` next to the main executable (or inside a `helpers/` subdirectory). Keep both binaries co-located when packaging or moving builds.

### Lint & Test

```bash
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+F` or `/` | Focus the search bar (games or active game's achievements) |
| `Ctrl+,` | Open Settings & Data Sources |
| `Ctrl+R` | Start a library sync |
| `Esc` | Close inspector, exit achievement detail view, or clear search |

---

## License

KeepFree is licensed under the **GNU General Public License v3.0 only** (`GPL-3.0-only`).
