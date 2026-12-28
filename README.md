# KeepFree

KeepFree is a local-first desktop application built with Tauri 2, React, TypeScript, and Rust for tracking Steam-to-GOG DRM-free game migrations. It indexes your Steam library and wishlist, matches titles against the GOG catalog, tracks live GOG prices and discounts, and exports structured migration reports.

## Features

### Multi-Source Library Sync
- **Built-In Steam Sign-In**: Opens an official Steam login window to read owned apps directly from your account session without requiring a Steam Web API key.
- **Steam Profile & Wishlist Sync**: Accepts a Steam profile URL or SteamID64 to sync your public Steam wishlist.
- **Optional Steam Web API Key**: Supports using a personal Steam Web API key as an alternative source.
- **GOG Public Profile Integration**: Accepts a GOG profile URL (`https://www.gog.com/u/<username>`) or username to sync both your owned GOG library and your GOG.com wishlist.
- **Offline Local Launcher Fallbacks**: Optionally detects and reads local Linux Steam files (`config/loginusers.vdf` and `appcache/packageinfo.vdf`) as well as local Heronite / Heroic Games Launcher `gog_library.json` caches.
- **Paste Import**: Supports pasting Markdown-formatted Steam game links (with optional playtime lines) for private profiles or offline workflows, with an option to immediately check GOG availability and pricing.

### Automated GOG Catalog Matching & Manual Overrides
- **Title Normalization**: Strips trademark symbols, punctuation, smart quotes, and iteratively removes edition, remaster, and bundle suffixes (such as GOTY, Definitive Edition, Director's Cut, Complete Pack) to recover base titles.
- **Release-Year Mismatch Guard**: Rejects false-positive matches where release years indicate a modern remake versus a classic original (for example, a 2019 remake matched against a 1998 release).
- **Match Classification**: Categorizes each title as `Exact`, `EditionOrBundle`, `NeedsReview` (fuzzy token overlap), or `Unavailable`.
- **Persistent Manual Overrides**: Allows overriding a game's match status, assigning a direct GOG store URL, toggling `Owned on GOG`, or marking a game as `Skipped`. Overrides persist across library syncs and cache clears.

### Analytics, Live Pricing & Deal Tracking
- **Analytics Overview**: Displays SVG radial progress rings for migration progress (Owned on GOG vs. Left to Buy) and GOG store coverage (GOG Available vs. Steam-Only), alongside estimated GOG purchase cost, active discount savings, and multi-currency formatting.
- **Refresh Deals**: Dedicated fast refresh action to update live GOG prices and discount percentages for unowned To-Buy games without running a full library sync.

### Library Views, Filtering & Virtualized Table
- **Sidebar Views**:
  - To Buy on GOG
  - All Indexed Games
  - GOG Available (Owned on Steam)
  - GOG Available (Steam Wishlist)
  - GOG.com Wishlist
  - Steam-Only (Owned on Steam)
  - Steam-Only (Wishlist)
  - Matches Needing Review
  - Already Owned on GOG
  - Skipped Games
- **Search, Filters & Sorting**: Filter by `On Sale`, `Not on GOG WL`, or `Hide Owned on GOG`; search by Steam title, GOG title, or Steam AppID; and sort ascending or descending by Name, Playtime, GOG Price, Discount %, or Release Year.
- **Virtualized Rendering**: Uses fixed-budget DOM virtualization to keep scrolling responsive on large game libraries.

### Report Export
Export your indexed library via a standard Save As dialog or one-click export directly to your Desktop:
- **Plain Text (`.txt`)**: Categorized migration report grouped by GOG availability and ownership status, including release year, playtime, pricing, discounts, and GOG URLs.
- **CSV (`.csv`)**: Tabular export with all match, pricing, and status fields, including cell sanitization against spreadsheet formula injection.
- **JSON (`.json`)**: Structured machine-readable export with generation timestamp, total count, and full game records.

### Themes & Appearance
- **Dark Presets**: Midnight Neon, Obsidian Slate, Synthwave Dusk.
- **Light Presets**: Daylight Frost, Warm Paper, Mint Breeze.
- **Custom Theme Builder**: Configure custom canvas, surface, primary/secondary accent, and text colors (automatic contrast or manual override) plus border stroke visibility.

### Local-First Storage & Security
- Stores all indexed games, manual overrides, and settings locally in a bundled SQLite database (`keepfree.db`) inside the system app data directory.
- Restricts external link opening to HTTPS URLs on Steam and GOG domains.
- Validates local read and export paths against parent-directory traversal and sensitive directories, and masks saved Steam API keys before returning settings to the frontend.

## Tech Stack

- **Frontend**: React 19, TypeScript, Vite, `lucide-react`
- **Desktop Framework**: Tauri 2 (`tauri-plugin-dialog`, `tauri-plugin-opener`)
- **Backend**: Rust (2021 edition), `tokio`, `reqwest` (`rustls-tls`), `rusqlite` (bundled SQLite), `serde` / `serde_json`, `csv`, `regex`, `chrono`

## Project Structure

```text
.
├── public/                     # Static assets (app logo)
├── src/                        # React + TypeScript frontend
│   ├── App.tsx                 # Main application layout, state, filtering, virtualization
│   ├── types.ts                # Shared frontend TypeScript types
│   ├── components/             # UI components (Sidebar, AnalyticsBento, GameRow, Modals)
│   ├── theme/                  # Theme presets, color math, and runtime theme engine
│   └── utils/                  # Currency formatting utilities
├── src-tauri/                  # Rust + Tauri 2 backend
│   ├── tauri.conf.json         # Tauri window, CSP, and Linux bundler configuration
│   ├── Cargo.toml              # Rust dependencies and release profile
│   └── src/
│       ├── lib.rs              # Tauri app builder, DB initialization, command registration
│       ├── commands.rs         # Tauri IPC commands and sync orchestration
│       ├── db.rs               # SQLite schema and persistence layer
│       ├── matcher.rs          # Title normalization, edition stripping, and GOG matching
│       ├── export.rs           # TXT, CSV, and JSON report generators
│       ├── models.rs           # Shared Rust data models
│       ├── steam/              # Steam Web API, VDF parser, and paste import parser
│       └── gog/                # GOG catalog search, public wishlist, and Heroic/Heronite loader
├── package.json
└── vite.config.ts
```

## Prerequisites

- [Node.js](https://nodejs.org/) (LTS recommended) and [pnpm](https://pnpm.io/)
- [Rust](https://www.rust-lang.org/tools/install) (stable toolchain)
- Tauri v2 system prerequisites for your operating system (on Linux, this includes WebKit2GTK, GTK 3, and `libssl` development libraries; see the [Tauri Prerequisites Guide](https://v2.tauri.app/start/prerequisites/)).

## Getting Started

1. Install frontend dependencies:

   ```bash
   pnpm install
   ```

2. Run the application in development mode:

   ```bash
   pnpm tauri dev
   ```

3. Build a production bundle (configured for Linux `.deb` and `.AppImage` targets):

   ```bash
   pnpm tauri build
   ```

## Basic Workflow

1. Open **Settings** and configure your data sources (sign in to Steam or enter your Steam profile URL/SteamID64, optionally enter your public GOG username, or enable local Steam/Heroic fallbacks).
2. Click **Sync Library** to fetch your games, match them against the GOG catalog, and pull live pricing.
3. Review any flagged titles under **Matches Needing Review** and apply manual match or URL overrides if needed.
4. Use **To Buy on GOG**, the **On Sale** filter, and **Refresh Deals** to track discounts and plan DRM-free purchases.
5. Use **Export** to save a `.txt`, `.csv`, or `.json` report.
