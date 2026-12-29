use crate::theme::ComputedTheme;
use crate::ui::modals::modal_shell;
use crate::ui::widgets::{gradient_pill_button, pill_button, toggle_switch};
use egui::{Key, Margin, RichText};
use egui_phosphor::regular as icons;
use regex::Regex;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

pub struct PasteImportModalState {
    pub open: bool,
    pub raw_text: String,
    pub run_gog_check: bool,
    cached_hash: u64,
    cached_count: usize,
}

impl Default for PasteImportModalState {
    fn default() -> Self {
        Self {
            open: false,
            raw_text: String::new(),
            run_gog_check: true,
            cached_hash: 0,
            cached_count: 0,
        }
    }
}

impl PasteImportModalState {
    pub fn clear(&mut self) {
        self.raw_text.clear();
        self.cached_hash = 0;
        self.cached_count = 0;
        self.open = false;
    }

    fn detected_count(&mut self) -> usize {
        let mut hasher = DefaultHasher::new();
        self.raw_text.hash(&mut hasher);
        let h = hasher.finish();
        if h == self.cached_hash {
            return self.cached_count;
        }
        static RE: OnceLock<Regex> = OnceLock::new();
        let re = RE.get_or_init(|| {
            Regex::new(
                r"\[([^\]]+)\]\(https?://(?:store\.steampowered\.com|steamcommunity\.com)/app/(\d+)[^)]*\)",
            )
            .unwrap()
        });
        let mut ids = HashSet::new();
        for cap in re.captures_iter(&self.raw_text) {
            if let Some(m) = cap.get(2) {
                ids.insert(m.as_str().to_string());
            }
        }
        self.cached_hash = h;
        self.cached_count = ids.len();
        self.cached_count
    }
}

pub struct PasteImportAction {
    pub raw_text: String,
    pub run_gog_check: bool,
}

pub fn render_paste_modal(
    ctx: &egui::Context,
    theme: &ComputedTheme,
    state: &mut PasteImportModalState,
    importing: bool,
) -> Option<PasteImportAction> {
    if !state.open {
        return None;
    }
    let p = &theme.palette;
    let detected = state.detected_count();
    let mut ctx_bundle = (state, None::<PasteImportAction>, false);

    let closed_by_shell = modal_shell(
        ctx,
        theme,
        "paste_import_modal",
        icons::CLIPBOARD_TEXT,
        "Paste Import — Steam All Games",
        580.0,
        !importing,
        &mut ctx_bundle,
        |ui, (state, _, _)| {
            ui.spacing_mut().item_spacing.y = 8.0;
            ui.label(
                RichText::new(
                    "Ideal for private Steam profiles or offline use. Copy your games from Steam's All Games tab (Markdown links like [Hollow Knight](https://store.steampowered.com/app/367520) and optional playtime lines) and paste below.",
                )
                .size(12.0)
                .color(p.text_secondary),
            );

            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Pasted Steam Games ({} unique AppIDs detected)",
                    detected
                ))
                .size(12.5)
                .strong()
                .color(p.text_primary),
            );

            egui::ScrollArea::vertical()
                .id_salt("paste_textarea_scroll")
                .max_height(210.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut state.raw_text)
                            .desired_rows(10)
                            .desired_width(f32::INFINITY)
                            .margin(Margin::same(10))
                            .background_color(p.bg_input)
                            .hint_text(
                                RichText::new(
                                    "[Hollow Knight](https://store.steampowered.com/app/367520)\n48.5 hrs on record\n\n[Cyberpunk 2077](https://store.steampowered.com/app/1091500)\n112.0 hrs on record",
                                )
                                .color(p.text_muted),
                            ),
                    );
                });

            if !state.raw_text.trim().is_empty() && detected == 0 {
                ui.label(
                    RichText::new(
                        "No Steam Markdown links found. Expected format: [Game Title](https://store.steampowered.com/app/12345)",
                    )
                    .size(11.5)
                    .color(p.amber_text),
                );
            }

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                toggle_switch(ui, theme, &mut state.run_gog_check);
                ui.label(
                    RichText::new(
                        "Immediately check GOG catalog availability & prices after import",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
        },
        |ui, (state, action, close_clicked)| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let btn_label = if importing {
                    "Importing...".to_string()
                } else if detected > 0 {
                    format!("Import {} Games", detected)
                } else {
                    "Import Games".to_string()
                };
                let ctrl_enter = ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
                if (!importing && detected > 0 && ctrl_enter)
                    || gradient_pill_button(ui, theme, &btn_label, !importing && detected > 0)
                        .clicked()
                {
                    *action = Some(PasteImportAction {
                        raw_text: state.raw_text.clone(),
                        run_gog_check: state.run_gog_check,
                    });
                }
                if pill_button(ui, theme, "Cancel", !importing).clicked() {
                    *close_clicked = true;
                }
            });
        },
    );

    let (state, action, close_clicked) = ctx_bundle;
    if closed_by_shell || close_clicked {
        state.open = false;
    }

    action
}
