use crate::theme::{font_medium, font_semibold, ComputedTheme};
use crate::ui::modals::modal_shell;
use crate::ui::widgets::{
    badge, dropdown_menu_item, gradient_pill_button, inset_frame, lerp_color, mini_action_pill,
    pill_button, pill_button_colored, pill_dropdown_trigger, themed_text_input,
    themed_text_input_width, toggle_switch,
};
use egui::{
    pos2, vec2, Align, Color32, CornerRadius, Frame, Layout, Margin, RichText, Sense, Stroke,
    StrokeKind, Ui,
};
use egui_phosphor::regular as icons;
use keepfree_core::gog::oauth::GOG_LOGIN_URL;
use keepfree_core::models::{AppSettings, LocalSteamAccount, SteamCefAccess};
use keepfree_core::steam::api::STEAM_COUNTRY_OPTIONS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Accounts,
    Advanced,
}

pub struct SettingsModalState {
    pub open: bool,
    pub active_tab: SettingsTab,
    pub draft: AppSettings,
    pub local_accounts: Vec<LocalSteamAccount>,
    pub detect_msg: Option<(String, bool)>,
    pub gog_detect_msg: Option<(String, bool)>,
    pub error_msg: Option<String>,
    pub saving: bool,
    pub gog_window_busy: bool,
    pub steam_window_busy: bool,
    pub show_gog_browser_fallback: bool,
    pub gog_manual_code: String,
    pub gog_notice: Option<(String, bool)>,
    pub steam_notice: Option<(String, bool)>,
    pub confirm_clear_until: Option<f64>,
    pub confirm_signout_until: Option<f64>,
}

impl Default for SettingsModalState {
    fn default() -> Self {
        Self {
            open: false,
            active_tab: SettingsTab::Accounts,
            draft: AppSettings::default(),
            local_accounts: Vec::new(),
            detect_msg: None,
            gog_detect_msg: None,
            error_msg: None,
            saving: false,
            gog_window_busy: false,
            steam_window_busy: false,
            show_gog_browser_fallback: false,
            gog_manual_code: String::new(),
            gog_notice: None,
            steam_notice: None,
            confirm_clear_until: None,
            confirm_signout_until: None,
        }
    }
}

impl SettingsModalState {
    pub fn open_with(&mut self, settings: &AppSettings) {
        self.active_tab = SettingsTab::Accounts;
        self.draft = settings.clone();
        self.local_accounts.clear();
        self.detect_msg = None;
        self.gog_detect_msg = None;
        self.error_msg = None;
        self.saving = false;
        self.gog_notice = None;
        self.steam_notice = None;
        self.confirm_clear_until = None;
        self.confirm_signout_until = None;
        self.open = true;
    }
}

pub enum SettingsAction {
    Save(Box<AppSettings>),
    ClearLibrary,
    OpenThemes,
    CheckSteamCef,
    StartSteamWindowLogin,
    StartGogWindowLogin,
    OpenGogBrowserUrl(String),
    OpenExternalUrl(String),
    SubmitGogManualCode(String),
    LogoutGog,
    DetectLocalSteam(String),
    DetectLocalGog,
}

pub fn render_settings_modal(
    ctx: &egui::Context,
    theme: &ComputedTheme,
    state: &mut SettingsModalState,
    live_settings: &AppSettings,
    steam_cef: &SteamCefAccess,
) -> Option<SettingsAction> {
    if !state.open {
        return None;
    }

    let p = &theme.palette;
    let busy = state.saving || state.gog_window_busy || state.steam_window_busy;
    let can_close = !state.saving;
    let mut ctx_bundle = (state, None::<SettingsAction>, false);

    let closed_by_shell = modal_shell(
        ctx,
        theme,
        "settings_modal",
        icons::GEAR,
        "Settings & Data Sources",
        680.0,
        can_close,
        &mut ctx_bundle,
        |ui, (state, action, _)| {
            ui.spacing_mut().item_spacing.y = 14.0;

            // Segmented navigation bar
            render_tab_switcher(ui, theme, &mut state.active_tab);

            match state.active_tab {
                SettingsTab::Accounts => {
                    render_accounts_tab(ui, theme, state, live_settings, steam_cef, busy, action);
                }
                SettingsTab::Advanced => {
                    render_advanced_tab(ui, theme, state, busy, action);
                }
            }

            if let Some(ref err) = state.error_msg {
                inline_notice(ui, theme, err, true);
            }
        },
        |ui, (state, action, close_clicked)| {
            ui.horizontal(|ui| {
                let now = ui.input(|i| i.time);
                let clear_armed = state.confirm_clear_until.is_some_and(|until| now < until);
                if !clear_armed {
                    state.confirm_clear_until = None;
                }
                let clear_label = if clear_armed {
                    format!("{} Confirm Clear?", icons::WARNING)
                } else {
                    format!("{} Clear Cached Games", icons::TRASH)
                };
                if pill_button_colored(ui, theme, &clear_label, p.danger_text, !busy)
                    .on_hover_text("Clears cached games while preserving manual GOG overrides")
                    .clicked()
                {
                    if clear_armed {
                        state.confirm_clear_until = None;
                        state.error_msg = None;
                        *action = Some(SettingsAction::ClearLibrary);
                    } else {
                        state.confirm_clear_until = Some(now + 4.5);
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if gradient_pill_button(
                        ui,
                        theme,
                        if state.saving {
                            "Saving..."
                        } else {
                            "Save Settings"
                        },
                        !state.saving,
                    )
                    .clicked()
                    {
                        state.saving = true;
                        state.error_msg = None;
                        *action = Some(SettingsAction::Save(Box::new(state.draft.clone())));
                    }
                    if pill_button(ui, theme, "Cancel", !state.saving).clicked() {
                        *close_clicked = true;
                    }
                });
            });
        },
    );

    let (state, action, close_clicked) = ctx_bundle;
    if closed_by_shell || close_clicked {
        state.open = false;
    }

    action
}

fn render_tab_switcher(ui: &mut Ui, theme: &ComputedTheme, active_tab: &mut SettingsTab) {
    let p = &theme.palette;
    let total_w = ui.available_width();
    Frame::new()
        .fill(p.bg_inset)
        .stroke(theme.stroke(p.border_subtle))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
            let inner_w = (total_w - 8.0).max(240.0);
            let gap = 4.0;
            let seg_w = ((inner_w - gap) * 0.5).max(110.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (tab, icon, label) in [
                    (SettingsTab::Accounts, icons::PLUGS_CONNECTED, "Accounts & Preferences"),
                    (SettingsTab::Advanced, icons::SLIDERS_HORIZONTAL, "Advanced & Fallbacks"),
                ] {
                    let selected = *active_tab == tab;
                    let (rect, resp) = ui.allocate_exact_size(vec2(seg_w, 32.0), Sense::click());
                    if ui.is_rect_visible(rect) {
                        let hover_t =
                            ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.14);
                        let active_t = ui
                            .ctx()
                            .animate_bool_with_time(resp.id.with("sel"), selected, 0.16);
                        let fill = lerp_color(
                            lerp_color(Color32::TRANSPARENT, p.bg_hover_subtle, hover_t),
                            p.bg_card_elevated,
                            active_t,
                        );
                        if fill.a() > 0 {
                            ui.painter().rect_filled(rect, CornerRadius::same(8), fill);
                        }
                        if active_t > 0.05 {
                            let stroke_col = lerp_color(Color32::TRANSPARENT, p.border_cyan, active_t * 0.7);
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(8),
                                Stroke::new(1.0_f32, stroke_col),
                                StrokeKind::Inside,
                            );
                        }
                        let text_col = lerp_color(
                            lerp_color(p.text_secondary, p.text_primary, hover_t),
                            p.text_primary,
                            active_t,
                        );
                        let icon_col = lerp_color(
                            lerp_color(p.text_muted, p.text_primary, hover_t),
                            p.cyan_text,
                            active_t,
                        );
                        let font = if selected {
                            font_semibold(12.5)
                        } else {
                            font_medium(12.5)
                        };
                        let text_g = ui.painter().layout_no_wrap(label.to_string(), font, text_col);
                        let icon_g = ui.painter().layout_no_wrap(
                            icon.to_string(),
                            egui::FontId::proportional(14.0),
                            icon_col,
                        );
                        let icon_w = icon_g.size().x;
                        let content_w = icon_w + 7.0 + text_g.size().x;
                        let start_x = rect.center().x - content_w * 0.5;
                        ui.painter().galley(
                            pos2(start_x, rect.center().y - icon_g.size().y * 0.5),
                            icon_g,
                            icon_col,
                        );
                        ui.painter().galley(
                            pos2(
                                start_x + icon_w + 7.0,
                                rect.center().y - text_g.size().y * 0.5,
                            ),
                            text_g,
                            text_col,
                        );
                    }
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        *active_tab = tab;
                    }
                }
            });
        });
}

fn render_accounts_tab(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut SettingsModalState,
    live_settings: &AppSettings,
    steam_cef: &SteamCefAccess,
    busy: bool,
    action: &mut Option<SettingsAction>,
) {
    let p = &theme.palette;

    // 1. GOG Account Card
    inset_frame(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(
                RichText::new(icons::GAME_CONTROLLER)
                    .size(16.0)
                    .color(p.violet_text),
            );
            ui.label(
                RichText::new("GOG Account")
                    .font(font_semibold(13.5))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if live_settings.gog_oauth_connected {
                    let label = live_settings
                        .gog_oauth_username
                        .as_deref()
                        .map(|u| format!("Connected · {}", u))
                        .unwrap_or_else(|| "Connected".to_string());
                    badge(
                        ui,
                        &label,
                        p.emerald_bg,
                        p.emerald_text,
                        Some(p.emerald_border),
                    );
                } else {
                    badge(ui, "Not connected", p.bg_badge_neutral, p.text_muted, None);
                }
            });
        });

        ui.horizontal(|ui| {
            let text_w = (ui.available_width() - 250.0).max(200.0);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.label(
                    RichText::new(
                        "Syncs your owned GOG library, wishlist, and achievements—even on private profiles.",
                    )
                    .size(12.0)
                    .color(p.text_secondary),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if live_settings.gog_oauth_connected {
                    let now = ui.input(|i| i.time);
                    let armed = state
                        .confirm_signout_until
                        .is_some_and(|until| now < until);
                    if !armed {
                        state.confirm_signout_until = None;
                    }
                    let signout_label = if armed {
                        format!("{} Confirm?", icons::WARNING)
                    } else {
                        format!("{} Sign Out", icons::SIGN_OUT)
                    };
                    if pill_button_colored(ui, theme, &signout_label, p.danger_text, !busy)
                        .clicked()
                    {
                        if armed {
                            state.confirm_signout_until = None;
                            *action = Some(SettingsAction::LogoutGog);
                        } else {
                            state.confirm_signout_until = Some(now + 4.5);
                        }
                    }

                    let reauth_label = if state.gog_window_busy {
                        format!("{} Waiting...", icons::SIGN_IN)
                    } else {
                        format!("{} Re-authenticate", icons::ARROWS_CLOCKWISE)
                    };
                    if pill_button(ui, theme, &reauth_label, !busy).clicked() {
                        state.gog_window_busy = true;
                        state.gog_notice = None;
                        *action = Some(SettingsAction::StartGogWindowLogin);
                    }
                } else {
                    let signin_label = if state.gog_window_busy {
                        format!("{} Waiting for GOG login...", icons::SIGN_IN)
                    } else {
                        format!("{} Sign in to GOG", icons::SIGN_IN)
                    };
                    if gradient_pill_button(ui, theme, &signin_label, !busy).clicked() {
                        state.gog_window_busy = true;
                        state.gog_notice = None;
                        *action = Some(SettingsAction::StartGogWindowLogin);
                    }
                }
            });
        });

        if let Some((ref msg, is_err)) = state.gog_notice {
            inline_notice(ui, theme, msg, is_err);
        }

        // Only surface manual browser fallback directly here if the login window failed
        if state.show_gog_browser_fallback {
            hairline_divider(ui, p.border_subtle);
            render_gog_manual_code_box(ui, theme, state, busy, action);
        }
    });

    // 2. Steam Account Card
    inset_frame(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(
                RichText::new(icons::STEAM_LOGO)
                    .size(16.0)
                    .color(p.steam_text),
            );
            ui.label(
                RichText::new("Steam Account")
                    .font(font_semibold(13.5))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (cef_bg, cef_fg, cef_border) = match steam_cef {
                    SteamCefAccess::Ready { .. } => {
                        (p.emerald_bg, p.emerald_text, Some(p.emerald_border))
                    }
                    SteamCefAccess::NeedsRestart | SteamCefAccess::PortTaken { .. } => {
                        (p.amber_bg, p.amber_text, None)
                    }
                    _ => (p.bg_badge_neutral, p.text_muted, None),
                };
                badge(ui, steam_cef.label(), cef_bg, cef_fg, cef_border);
            });
        });

        // Row A: Local Steam Client (Zero-Login)
        settings_action_row(
            ui,
            theme,
            "Local Steam Client",
            "Enables Steam's local debug flag (.cef-enable-remote-debugging) to read owned games, playtime, and achievements without logging in. Disabling removes the flag.",
            126.0,
            |ui| {
                toggle_switch(ui, theme, &mut state.draft.steam_cef_enabled);
                if mini_action_pill(
                    ui,
                    theme,
                    &format!("{} Check", icons::ARROWS_CLOCKWISE),
                    false,
                )
                .clicked()
                {
                    *action = Some(SettingsAction::CheckSteamCef);
                }
            },
        );

        hairline_divider(ui, p.border_subtle);

        // Row B: Steam Web Session
        let has_web_session = live_settings.steam_web_owned_count > 0;
        let web_subtitle = if has_web_session {
            if live_settings.steam_web_wishlist_count > 0 {
                format!(
                    "Session cached: {} owned apps · {} wishlist items",
                    live_settings.steam_web_owned_count, live_settings.steam_web_wishlist_count
                )
            } else {
                format!(
                    "Session cached: {} owned apps",
                    live_settings.steam_web_owned_count
                )
            }
        } else {
            "Sign in once to also sync your library and private Steam wishlist.".to_string()
        };

        ui.horizontal(|ui| {
            let text_w = (ui.available_width() - 196.0).max(200.0);
            ui.vertical(|ui| {
                ui.set_max_width(text_w);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new("Steam Web Session")
                        .font(font_medium(12.5))
                        .color(p.text_primary),
                );
                ui.label(
                    RichText::new(&web_subtitle).size(11.5).color(if has_web_session {
                        p.emerald_text
                    } else {
                        p.text_muted
                    }),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let steam_btn_label = if state.steam_window_busy {
                    format!("{} Waiting...", icons::SIGN_IN)
                } else if has_web_session {
                    format!("{} Refresh Session", icons::ARROWS_CLOCKWISE)
                } else {
                    format!("{} Sign in to Steam", icons::SIGN_IN)
                };
                let clicked = if has_web_session {
                    pill_button(ui, theme, &steam_btn_label, !busy).clicked()
                } else {
                    gradient_pill_button(ui, theme, &steam_btn_label, !busy).clicked()
                };
                if clicked {
                    state.steam_window_busy = true;
                    state.steam_notice = None;
                    *action = Some(SettingsAction::StartSteamWindowLogin);
                }
            });
        });

        if let Some((ref msg, is_err)) = state.steam_notice {
            inline_notice(ui, theme, msg, is_err);
        }
    });

    // 3. Preferences Card (Appearance + Steam Store Region)
    inset_frame(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new(icons::SLIDERS).size(15.0).color(p.cyan_text));
            ui.label(
                RichText::new("Preferences")
                    .font(font_semibold(13.5))
                    .color(p.text_primary),
            );
        });

        settings_action_row(
            ui,
            theme,
            "Appearance & Themes",
            "Switch between Dark, Light, or build a custom color palette.",
            168.0,
            |ui| {
                if pill_button(
                    ui,
                    theme,
                    &format!("{} Customize Theme", icons::PALETTE),
                    true,
                )
                .clicked()
                {
                    *action = Some(SettingsAction::OpenThemes);
                }
            },
        );

        hairline_divider(ui, p.border_subtle);

        settings_action_row(
            ui,
            theme,
            "Steam Store Region",
            "Currency and regional pricing used when checking Steam deals.",
            188.0,
            |ui| {
                let current_label = STEAM_COUNTRY_OPTIONS
                    .iter()
                    .find(|(cc, _)| cc.eq_ignore_ascii_case(&state.draft.steam_country_code))
                    .map(|(_, lbl)| *lbl)
                    .unwrap_or("United States (USD)");
                let popup_id = ui.make_persistent_id("settings_steam_region_popup");
                let is_open = ui.memory(|m| m.is_popup_open(popup_id));
                let trigger = pill_dropdown_trigger(ui, theme, current_label, is_open);
                if trigger.clicked() {
                    ui.memory_mut(|m| m.toggle_popup(popup_id));
                }
                egui::popup_below_widget(
                    ui,
                    popup_id,
                    &trigger,
                    egui::PopupCloseBehavior::CloseOnClick,
                    |ui| {
                        ui.set_min_width(230.0);
                        egui::ScrollArea::vertical()
                            .max_height(240.0)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for (cc, lbl) in STEAM_COUNTRY_OPTIONS {
                                    let selected =
                                        cc.eq_ignore_ascii_case(&state.draft.steam_country_code);
                                    if dropdown_menu_item(ui, theme, None, lbl, selected).clicked()
                                    {
                                        state.draft.steam_country_code = (*cc).to_string();
                                    }
                                }
                            });
                    },
                );
            },
        );
    });
}

fn render_advanced_tab(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut SettingsModalState,
    busy: bool,
    action: &mut Option<SettingsAction>,
) {
    let p = &theme.palette;

    // 1. Steam Profile & Web API Card
    inset_frame(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new(icons::KEY).size(15.0).color(p.steam_text));
            ui.label(
                RichText::new("Manual Steam Profile & Web API")
                    .font(font_semibold(13.5))
                    .color(p.text_primary),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if state.draft.has_steam_api_key {
                    badge(
                        ui,
                        "API Key Saved",
                        p.emerald_bg,
                        p.emerald_text,
                        Some(p.emerald_border),
                    );
                } else {
                    badge(ui, "Optional", p.bg_badge_neutral, p.text_muted, None);
                }
            });
        });

        ui.label(
            RichText::new(
                "Used as a fallback for public Steam profiles or fetching achievements via the Steam Web API.",
            )
            .size(11.5)
            .color(p.text_muted),
        );

        // Steam Profile / ID64
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                field_label(ui, theme, "Steam Profile URL or SteamID64");
                if let Some(ref resolved) = state.draft.resolved_steam_id {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("ID64: {}", resolved))
                                .monospace()
                                .size(11.0)
                                .color(p.text_muted),
                        );
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let w = if state.draft.use_local_fallbacks {
                    (ui.available_width() - 96.0).max(200.0)
                } else {
                    ui.available_width()
                };
                themed_text_input_width(
                    ui,
                    theme,
                    &mut state.draft.steam_id_input,
                    "https://steamcommunity.com/id/yourname or 76561198...",
                    false,
                    w,
                );
                if state.draft.use_local_fallbacks
                    && pill_button(
                        ui,
                        theme,
                        &format!("{} Detect", icons::USER_CHECK),
                        !busy,
                    )
                    .clicked()
                {
                    *action = Some(SettingsAction::DetectLocalSteam(
                        state.draft.steam_path.clone(),
                    ));
                }
            });

            if let Some((ref msg, is_err)) = state.detect_msg {
                inline_notice(ui, theme, msg, is_err);
            }
            if state.local_accounts.len() > 1 {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for acc in &state.local_accounts {
                        ui.push_id(&acc.steam_id, |ui| {
                            if mini_action_pill(
                                ui,
                                theme,
                                &format!("{} ({})", acc.persona_name, acc.steam_id),
                                false,
                            )
                            .clicked()
                            {
                                state.draft.steam_id_input = acc.steam_id.clone();
                            }
                        });
                    }
                });
            }
        });

        // Steam Web API Key
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            ui.horizontal(|ui| {
                field_label(ui, theme, "Steam Web API Key");
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if mini_action_pill(
                        ui,
                        theme,
                        &format!("{} Get Key", icons::ARROW_SQUARE_OUT),
                        false,
                    )
                    .on_hover_text("Open Steam Web API Key page (steamcommunity.com/dev/apikey)")
                    .clicked()
                    {
                        *action = Some(SettingsAction::OpenExternalUrl(
                            "https://steamcommunity.com/dev/apikey".to_string(),
                        ));
                    }
                });
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let show_clear =
                    state.draft.has_steam_api_key && state.draft.steam_api_key.is_empty();
                let w = if show_clear {
                    (ui.available_width() - 78.0).max(200.0)
                } else {
                    ui.available_width()
                };
                let placeholder = if state.draft.has_steam_api_key {
                    "Saved securely — leave blank to keep, or enter new key"
                } else {
                    "Optional: paste your Steam Web API key"
                };
                themed_text_input_width(
                    ui,
                    theme,
                    &mut state.draft.steam_api_key,
                    placeholder,
                    true,
                    w,
                );
                if show_clear && pill_button(ui, theme, "Clear", !busy).clicked() {
                    state.draft.steam_api_key.clear();
                    state.draft.has_steam_api_key = false;
                }
            });
        });
    });

    // 2. GOG Fallback Options Card
    inset_frame(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(
                RichText::new(icons::GAME_CONTROLLER)
                    .size(15.0)
                    .color(p.violet_text),
            );
            ui.label(
                RichText::new("GOG Fallback Options")
                    .font(font_semibold(13.5))
                    .color(p.text_primary),
            );
        });

        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            field_label(ui, theme, "Public GOG Profile URL or Username (Optional)");
            themed_text_input(
                ui,
                theme,
                &mut state.draft.gog_username,
                "https://www.gog.com/u/YourName",
                false,
            );
        });

        hairline_divider(ui, p.border_subtle);
        render_gog_manual_code_box(ui, theme, state, busy, action);
    });

    // 3. Offline Local Launcher Fallbacks Card
    inset_frame(theme).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 10.0;

        settings_action_row(
            ui,
            theme,
            "Offline Local Launcher Fallbacks",
            "Read local Steam VDF and Heronite/Heroic GOG cache files when online sync is unavailable.",
            60.0,
            |ui| {
                toggle_switch(ui, theme, &mut state.draft.use_local_fallbacks);
            },
        );

        if state.draft.use_local_fallbacks {
            hairline_divider(ui, p.border_subtle);

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                field_label(ui, theme, "Local Steam Directory");
                themed_text_input(
                    ui,
                    theme,
                    &mut state.draft.steam_path,
                    "~/.local/share/Steam",
                    false,
                );
                ui.label(
                    RichText::new("Reads config/loginusers.vdf and appcache/packageinfo.vdf.")
                        .size(11.0)
                        .color(p.text_muted),
                );
            });

            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 5.0;
                field_label(ui, theme, "Heronite / Heroic Local GOG Cache");
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let w = (ui.available_width() - 96.0).max(200.0);
                    themed_text_input_width(
                        ui,
                        theme,
                        &mut state.draft.heroic_library_path,
                        "~/.local/share/heronite/store_cache/gog_library.json",
                        false,
                        w,
                    );
                    if pill_button(
                        ui,
                        theme,
                        &format!("{} Detect", icons::GAME_CONTROLLER),
                        !busy,
                    )
                    .clicked()
                    {
                        *action = Some(SettingsAction::DetectLocalGog);
                    }
                });
                if let Some((ref msg, is_err)) = state.gog_detect_msg {
                    inline_notice(ui, theme, msg, is_err);
                }
            });
        }
    });
}

fn render_gog_manual_code_box(
    ui: &mut Ui,
    theme: &ComputedTheme,
    state: &mut SettingsModalState,
    busy: bool,
    action: &mut Option<SettingsAction>,
) {
    let p = &theme.palette;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 6.0;
        ui.horizontal(|ui| {
            field_label(ui, theme, "Manual Browser OAuth Code");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if mini_action_pill(
                    ui,
                    theme,
                    &format!("{} Open GOG in Browser", icons::ARROW_SQUARE_OUT),
                    false,
                )
                .clicked()
                {
                    *action = Some(SettingsAction::OpenGogBrowserUrl(
                        GOG_LOGIN_URL.to_string(),
                    ));
                }
            });
        });
        ui.label(
            RichText::new(
                "Sign in using your browser, then paste the final redirect URL (containing &code=...) below.",
            )
            .size(11.5)
            .color(p.text_muted),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let w = (ui.available_width() - 100.0).max(180.0);
            let code_resp = themed_text_input_width(
                ui,
                theme,
                &mut state.gog_manual_code,
                "Paste redirect URL or authorization code...",
                false,
                w,
            );
            let can_submit = !busy && !state.gog_manual_code.trim().is_empty();
            let enter_submit =
                code_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && can_submit;
            if enter_submit || pill_button(ui, theme, "Connect", can_submit).clicked() {
                let code = std::mem::take(&mut state.gog_manual_code);
                state.gog_window_busy = true;
                *action = Some(SettingsAction::SubmitGogManualCode(code));
            }
        });
    });
}

fn settings_action_row(
    ui: &mut Ui,
    theme: &ComputedTheme,
    title: &str,
    subtitle: &str,
    right_reserve: f32,
    right_controls: impl FnOnce(&mut Ui),
) {
    let p = &theme.palette;
    ui.horizontal(|ui| {
        let text_w = (ui.available_width() - right_reserve).max(180.0);
        ui.vertical(|ui| {
            ui.set_max_width(text_w);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(
                RichText::new(title)
                    .font(font_medium(12.5))
                    .color(p.text_primary),
            );
            ui.label(
                RichText::new(subtitle)
                    .size(11.5)
                    .color(p.text_muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            right_controls(ui);
        });
    });
}

fn hairline_divider(ui: &mut Ui, color: Color32) {
    let avail = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(avail, 1.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().line_segment(
            [pos2(rect.left(), rect.center().y), pos2(rect.right(), rect.center().y)],
            Stroke::new(1.0_f32, color),
        );
    }
}

fn inline_notice(ui: &mut Ui, theme: &ComputedTheme, msg: &str, is_err: bool) {
    let p = &theme.palette;
    let (bg, fg, icon) = if is_err {
        (p.magenta_bg, p.danger_text, icons::WARNING)
    } else {
        (p.emerald_bg, p.emerald_text, icons::CHECK_CIRCLE)
    };
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 20.0).max(120.0));
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 2.0);
                ui.label(RichText::new(icon).size(13.0).color(fg));
                ui.label(RichText::new(msg).size(11.5).color(fg));
            });
        });
}

fn field_label(ui: &mut Ui, theme: &ComputedTheme, text: &str) {
    ui.label(
        RichText::new(text)
            .font(font_medium(12.0))
            .color(theme.palette.text_secondary),
    );
}
