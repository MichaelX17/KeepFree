# Architecture Map

Concise structural map of KeepFree v0.2.0. Keep <=200 lines; no code snippets >5 lines.

## Workspace Crates

- `crates/keepfree-core` — Domain logic, SQLite persistence, Steam/GOG clients, matcher, CSV/JSON export.
  - `src/db.rs`: Bundled SQLite (WAL mode) init, schema, queries, settings/overrides/achievements storage.
  - `src/models.rs`: Shared domain structs (`Game`, `Override`, `Achievement`, sync/status types).
  - `src/secrets.rs`: OS keyring storage (`keyring` v3) for GOG OAuth tokens and Steam API key.
  - `src/service.rs`: High-level orchestration tying Steam, GOG, matcher, and DB together.
  - `src/matcher.rs`: Title/year/ID matching between Steam catalog and GOG catalog.
  - `src/export.rs`: Library/comparison export routines.
  - `src/login_helper.rs`: Spawns and communicates with `keepfree-login` helper binary.
  - `src/steam/{api,achievements,cef_client,paste,vdf,web_session}.rs`: Steam Web API, local VDF/CEF parsing, paste import, web session, achievements.
  - `src/gog/{oauth,catalog,wishlist,achievements,heroic}.rs`: GOG OAuth, catalog search, wishlist, achievements, Heroic launcher detection.
- `crates/keepfree-app` — Native desktop GUI (`eframe`/`egui` 0.31).
  - `src/main.rs`: App bootstrap; invokes `theme::apply_theme(&cc.egui_ctx)`.
  - `src/app.rs`: Root `eframe::App` state and panel composition.
  - `src/worker.rs`: Background `tokio` worker bridging async `keepfree-core` tasks to immediate-mode UI.
  - `src/theme.rs`, `src/theme/{color_math,engine,presets}.rs`: Custom 4-layer dark palette and typography engine.
  - `src/currency.rs`: Price/currency formatting helpers.
  - `src/ui/{topbar,sidebar,table,bento,inspector,achievements,progress,toast,widgets}.rs`: Main views and reusable widgets.
  - `src/ui/modals/{edit_match,paste,settings,theme}.rs`: Modal dialogs.
- `crates/keepfree-login` — Standalone OAuth/login webview helper (`wry` 0.55 + `webkit2gtk`/`tao`).
  - `src/main.rs`: Isolated webview login flow; must be co-located next to `keepfree`, in `helpers/`, or on `PATH`.

## CI & Packaging

- `.github/workflows/ci.yml` — Runs `cargo check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`.
- `.github/workflows/release.yml` — Builds `keepfree` + `keepfree-login` release binaries and packages a zstd-compressed Linux AppImage using `crates/keepfree-app/assets/keepfree.desktop` and `app-logo.png`.

## Data Flow

1. User action in `keepfree-app/src/ui/*` dispatches command to `worker.rs` (async `tokio` runtime).
2. `worker.rs` invokes `keepfree-core::service` -> Steam/GOG clients (`reqwest` rustls) or `login_helper.rs` -> `keepfree-login` subprocess.
3. `keepfree-core::matcher` resolves Steam-to-GOG matches; `db.rs` persists state in SQLite WAL.
4. `worker.rs` sends snapshots/progress back to `app.rs` for immediate-mode rendering and `egui-notify` toasts.

## SQLite Schema

Initialized in `crates/keepfree-core/src/db.rs` (`WAL`, `synchronous=NORMAL`, `busy_timeout=5000`):

- `settings (key PK, value)` — App settings and non-secret connection flags (GOG OAuth tokens & Steam API key stored in OS keyring via `secrets.rs`, with headless fallback).
- `games (steam_appid PK, title, owned_on_steam, on_wishlist, on_gog_wishlist, playtime_minutes, steam_*, gog_*, match_status, match_reason, owned_on_gog_auto, owned_gog_id, updated_at)` — Canonical game library and Steam/GOG price/match metadata.
- `overrides (steam_appid PK, manual_match_status, manual_owned_on_gog, skipped, manual_gog_url, updated_at)` — User manual match/ownership overrides.
- `achievement_summaries (platform, game_id -> PK, resolved_client_id, total_count, unlocked_count, status, last_error, last_synced_at)` — Per-game achievement sync status.
- `achievements (platform, game_id, achievement_key -> PK, sort_order, name, description, hidden, unlocked, unlocked_at, rarity_pct, icon_unlocked_url, icon_locked_url)` — Individual achievement records.

## External Dependencies

- **GUI**: `eframe`/`egui` 0.31, `egui-notify`, `egui-phosphor`, `rfd`.
- **Core**: `tokio` 1, `reqwest` 0.12 (`rustls-tls`, `json`, `gzip`), `rusqlite` 0.32 (`bundled`), `keyring` 3, `serde`/`serde_json`, `chrono`, `csv`, `regex`, `thiserror`, `dirs`, `futures`.
- **Login Helper**: `wry` 0.55 (`webkit2gtk`/`gtk3` on Linux, WebView2/`tao` on Windows).
