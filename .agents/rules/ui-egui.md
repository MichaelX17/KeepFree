# Project-Wide Rust + egui UI/UX Rules

All UI/UX implementation, styling, layout, and refactoring in this Cargo workspace MUST strictly follow these rules.

## 1. Custom 4-Layer Dark Surface Palette (No Stock Visuals)

- **Never** use stock `egui::Visuals::dark()` or `egui::Visuals::light()` defaults directly.
- Always apply the custom 4-layer dark surface palette via `theme::apply_theme(&cc.egui_ctx)`:
  - `bg_canvas`: `#0E1015` (deepest canvas / central backdrop)
  - `bg_panel`: `#151821` (sidebars, top/bottom chrome panels)
  - `bg_card`: `#1C202B` (cards, grouped containers, popups, modals)
  - `bg_interactive`: `#242936` (inputs, buttons, selectable controls)
  - `bg_interactive_hover`: `#2E3444` (hover state for interactive controls)
- **Borders**: Use subtle 1px hairline borders (`egui::Color32::from_white_alpha(12)`, `8` for soft dividers).
- **Accent**: Use one primary accent color (`#3B82F6`) for primary CTAs, active selections, focus rings, and links.

## 2. 8pt Spacing Grid & Soft Rounding

- Set `style.spacing.item_spacing = egui::vec2(8.0, 8.0)`.
- Set `style.spacing.button_padding = egui::vec2(14.0, 7.0)`.
- Use consistent soft corner rounding:
  - `9.0` for buttons, inputs, and interactive controls.
  - `10.0` for nested/inset containers and nav pills.
  - `14.0` for outer cards, containers, and modals.
- Apply `16.0` inner margins (`egui::Margin::same(16)`) on outer cards and `14.0` on inset containers.

## 3. Typography Scale & Measure

- Bundle **Plus Jakarta Sans** (`400`, `500`, `600`) and **JetBrains Mono** (`400`, `500`) and configure `egui::TextStyle` sizes globally:
  - `Heading`: `20.0` (`semibold`)
  - `Body`: `14.0` (`Proportional`)
  - `Button`: `13.5` (`medium`)
  - `Monospace`: `13.0` (`Monospace`)
  - `Small`: `11.5` (`Proportional`)
- Constrain readable prose and descriptive text blocks to `max_width(560.0)`.

## 4. Immediate-Mode UX Architecture

Structure the desktop viewport using standard egui panels:
- `TopBottomPanel::top`: `46.0` height for primary toolbars and view actions.
- `SidePanel::left`: `224.0–264.0` width for navigation and trees.
- `SidePanel::right`: `270.0–330.0` width for property inspectors.
- `CentralPanel`: main data viewport / content canvas (`16.0` inner margin).
- `TopBottomPanel::bottom`: `28.0` height for telemetry and status indicators.

## 5. Property Inspector Alignment

- Always use 2-column `egui::Grid` layouts for key-value settings and inspector rows—**never** misaligned horizontal rows.
- Hide secondary or advanced settings inside `egui::CollapsingHeader`.

## 6. Empty States & Non-Blocking Feedback

- Render centered empty states with a clear action CTA whenever lists, tables, or viewports have no data.
- Use non-blocking status pills or toasts (`egui-notify`) for transient feedback instead of modal popups.

## 7. Rust Performance & Safety

- **Zero `format!()` allocations** inside hot 60+ FPS render loops unless underlying values actually change (memoize formatted strings and derived stats).
- Always use deterministic `ui.push_id(...)` inside loops and dynamic lists.
- Maintain a clean separation between transient UI state (hover, search input, modals, selection) and domain/persisted state.
