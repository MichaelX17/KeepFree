---
name: rust-gui
description: Rust + egui desktop GUI layout, state idioms, panel structure, keyboard navigation, and theme architecture adapted from brenordv/rust-pad.
---

# Rust GUI Layout & State Idioms (egui)

Reference guidelines sourced from `brenordv/rust-pad` (`ui-guidelines.md` included alongside this file) and adapted for Rust + `egui` desktop applications.

## 1. Panel & Chrome Architecture

- Organize the desktop shell into predictable, flat panels separated by **1px hairline borders** (reserve soft shadows for floating menus, popups, and dialogs):
  - **Top toolbar / header**: `TopBottomPanel::top` (`36.0–40.0` height) with primary actions and global filters.
  - **Left navigation / explorer**: `SidePanel::left` (`220.0–260.0` default width, resizable) with clear section labels (`11.5pt`), consistent row heights (`26.0–32.0`), and active-row accent indicator.
  - **Right property inspector**: `SidePanel::right` (`260.0–320.0` width) using 2-column `egui::Grid` for key-value pairs and `egui::CollapsingHeader` for secondary controls.
  - **Main viewport**: `CentralPanel` for primary data views, tables, or canvases.
  - **Bottom telemetry / status bar**: `TopBottomPanel::bottom` (`24.0` height) with segmented status pills and live counters.

## 2. State & Immediate-Mode Idioms

- **Separate transient UI state from domain state**: Keep filter text, hover/selection indices, modal open flags, and scroll/layout state in UI structs; keep persisted models and business logic in core crates.
- **Deterministic IDs**: Always wrap repeated rows, cards, and dynamic controls in `ui.push_id(stable_key, |ui| ...)` to avoid widget state collisions.
- **Zero-allocation hot paths**: Avoid per-frame `format!()` or `Vec` allocations inside 60+ FPS loops; memoize derived stats, formatted strings, and filtered index lists, recomputing only when version counters or inputs change.
- **Single source of truth for selection**: When a sidebar item, tab, or table row represents the active selection, synchronize visual indicators (accent tint + left/top bar) from the same state enum/ID.
- **Keyboard-first interaction**: Support standard shortcuts, `Enter`/`Escape` in dialogs, and clear focus rings without trapping focus.

## 3. Contrast, Elevation & Visual Discipline

- Enforce **WCAG AA contrast (≥ 4.5:1)** for body and control text against their containing surfaces.
- Never use raw `#000000` or `#FFFFFF` for chrome surfaces; build a 4-layer neutral surface ramp (`canvas` → `panel` → `card` → `interactive`).
- Reserve the primary accent color for active states, primary CTAs, focus rings, and selections—never as a large fill behind body copy.
- Keep full reference details in `ui-guidelines.md`.
