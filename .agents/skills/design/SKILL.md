---
name: design
description: Native desktop UI/UX workflow for keepfree-app (egui/eframe 0.31), custom 4-layer palette, and render-loop verification.
---

# Design Skill

Native desktop UI/UX workflow for `crates/keepfree-app` (`egui`/`eframe` 0.31).

## Scope

- `crates/keepfree-app/src/theme.rs`, `crates/keepfree-app/src/theme/**`
- `crates/keepfree-app/src/ui/**`, `crates/keepfree-app/src/app.rs`

## Invariants

- Follow `.agents/rules/ui-egui.md` strictly (4-layer dark palette, 8pt grid, soft rounding, Plus Jakarta Sans + JetBrains Mono scale).
- Never use stock `egui::Visuals::dark()` or `egui::Visuals::light()` outside `src/theme.rs` and `src/theme/`.
- Always initialize theming via `theme::apply_theme(&cc.egui_ctx)` in `src/main.rs`.
- Use 2-column `egui::Grid` in property inspectors, deterministic `ui.push_id(...)` in loops, and non-blocking `egui-notify` toasts.
- Memoize formatted strings; avoid `format!()` allocations inside hot 60+ FPS render paths.

## Verify

Run:
```bash
python3 .agents/skills/design/verify.py
```
Expected output:
`OK: design checks passed (custom theme enforced, no stock Visuals)`
