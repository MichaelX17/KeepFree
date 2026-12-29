#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod currency;
mod theme;
mod ui;
mod worker;

use app::KeepFreeApp;
use keepfree_core::db::Database;
use keepfree_core::service::KeepFreeService;
use std::sync::Arc;

const LOGO_PNG: &[u8] = include_bytes!("../assets/app-logo.png");
const FONT_SANS_REGULAR: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-400.ttf");
const FONT_SANS_MEDIUM: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-500.ttf");
const FONT_SANS_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-600.ttf");
const FONT_MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-400.ttf");
const FONT_MONO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-500.ttf");

fn load_window_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(LOGO_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    fonts.font_data.insert(
        "plus_jakarta_regular".to_owned(),
        Arc::new(egui::FontData::from_static(FONT_SANS_REGULAR)),
    );
    fonts.font_data.insert(
        "plus_jakarta_medium".to_owned(),
        Arc::new(egui::FontData::from_static(FONT_SANS_MEDIUM)),
    );
    fonts.font_data.insert(
        "plus_jakarta_semibold".to_owned(),
        Arc::new(egui::FontData::from_static(FONT_SANS_SEMIBOLD)),
    );
    fonts.font_data.insert(
        "jetbrains_mono_regular".to_owned(),
        Arc::new(egui::FontData::from_static(FONT_MONO_REGULAR)),
    );
    fonts.font_data.insert(
        "jetbrains_mono_medium".to_owned(),
        Arc::new(egui::FontData::from_static(FONT_MONO_MEDIUM)),
    );

    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.insert(0, "plus_jakarta_regular".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.insert(0, "jetbrains_mono_regular".to_owned());
    }

    let prop_fallbacks: Vec<String> = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut medium_family = vec!["plus_jakarta_medium".to_owned()];
    medium_family.extend(prop_fallbacks.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name("medium".into()), medium_family);

    let mut semibold_family = vec!["plus_jakarta_semibold".to_owned()];
    semibold_family.extend(prop_fallbacks.iter().cloned());
    fonts
        .families
        .insert(egui::FontFamily::Name("semibold".into()), semibold_family);

    let mono_fallbacks: Vec<String> = fonts
        .families
        .get(&egui::FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    let mut mono_medium_family = vec!["jetbrains_mono_medium".to_owned()];
    mono_medium_family.extend(mono_fallbacks);
    fonts.families.insert(
        egui::FontFamily::Name("mono_medium".into()),
        mono_medium_family,
    );

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result {
    let db_path = keepfree_core::default_db_path().expect("Failed to resolve KeepFree data path");
    let db = Database::open(&db_path).expect("Failed to initialize KeepFree SQLite database");
    let service = Arc::new(KeepFreeService::new(db));

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("KeepFree")
        .with_inner_size([1340.0, 860.0])
        .with_min_inner_size([960.0, 640.0]);
    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "KeepFree",
        options,
        Box::new(move |cc| {
            configure_fonts(&cc.egui_ctx);
            theme::apply_theme(&cc.egui_ctx);
            Ok(Box::new(KeepFreeApp::new(cc, Arc::clone(&service))))
        }),
    )
}
