---
name: native-desktop-polish
description: Adapts jakubkrehel/skills spacing, typography, and visual hierarchy principles specifically for Rust + egui native desktop rendering.
---

# Native Desktop UI Polish & Spacing Principles (egui Adaptation)

Adapts the core principles from `jakubkrehel/skills` (`better-layout`, `better-typography`, `better-ui`, `better-colors`, `better-interface`) to native immediate-mode rendering in Rust + `egui`.

## 1. Spacing & Grouping (8pt Grid)

- **Group with space first, surfaces second, hairlines last**:
  - Within a group: `8.0` (`style.spacing.item_spacing = egui::vec2(8.0, 8.0)`).
  - Between distinct groups/sections: at least `2×` the inner gap (`16.0` via `ui.add_space(16.0)`).
  - Container inner margins: `12.0` (`egui::Margin::same(12)`) on `Frame::group` and cards.
- **Shared alignment edges**: Align labels, inputs, and values on shared vertical edges using `egui::Grid::new(...).num_columns(2)` rather than ad-hoc horizontal rows.
- **Control clearance**: Give buttons comfortable hit targets (`button_padding = egui::vec2(12.0, 6.0)`); give borderless icon/text controls extra horizontal breathing room so hit rects never feel crowded.
- **Prevent clipping on resize**: Never hard-code pixel widths on text labels; constrain long-form text with `ui.set_max_width(560.0)` and allow wrapping or explicit truncation (`Label::new(...).truncate()`) paired with `.on_hover_text(full_text)`.

## 2. Typography & Visual Hierarchy

- **Strict semantic type scale** (configured in `ctx.style_mut(|s| s.text_styles)`):
  - `TextStyle::Heading`: `20.0` (Proportional) — view titles and primary section headers.
  - `TextStyle::Body`: `14.0` (Proportional) — default copy, table cells, descriptions.
  - `TextStyle::Button`: `13.5` (Proportional) — interactive button labels.
  - `TextStyle::Monospace`: `13.0` (Monospace) — IDs, prices, counters, paths, telemetry.
  - `TextStyle::Small`: `11.5` (Proportional) — captions, metadata, badges, status bar.
- **Tabular numbers for changing values**: Render numeric columns, prices, percentages, and timers with `TextStyle::Monospace` (or tabular figures) so values never jitter horizontally when updated.
- **Measure cap**: Cap readable prose, empty-state descriptions, and help copy at `560.0` logical pixels (`~60–75` characters per line).

## 3. Surface Hierarchy & Interactive Clarity

- **4-layer dark surface ramp**: Establish depth with luminance steps rather than heavy drop shadows:
  1. `bg_canvas` (`#0E1015`) — deepest viewport / window backdrop
  2. `bg_panel` (`#151821`) — sidebars, toolbars, structural panels
  3. `bg_card` (`#1C202B`) — elevated cards, groups, floating modals
  4. `bg_interactive` (`#242936`, hover `#2E3444`) — inputs, buttons, interactive pills
- **Subtle separation**: Use 1px hairline strokes (`Color32::from_white_alpha(18)`) for card/panel boundaries.
- **Consistent rounding**: `6.0` for buttons/inputs/controls; `10.0` for cards, containers, and modals.
- **One primary action per view**: Highlight a single primary CTA with the accent color (`#3B82F6`); keep secondary actions neutral and tuck overflow actions into menus or `CollapsingHeader`s.
- **Non-blocking feedback & actionable empty states**: Use centered empty states with a clear CTA when a list/viewport is empty, and surface transient feedback via non-blocking status pills or toasts (`egui-notify`) instead of modal popups.
