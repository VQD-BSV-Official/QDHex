#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod ui;
mod util;

use eframe::egui;
use app::App;

fn main() -> eframe::Result {
    let mut app = App::default();
    eframe::run_native(
        "QDHex",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1200.0, 800.0])
                .with_min_inner_size([600.0, 400.0])
                .with_icon(load_icon()),
            ..Default::default()
        },
        Box::new(|cc| {
            egui_extras::install_image_loaders(&cc.egui_ctx);
            app.bpr = 16;
            if let Some(s) = cc.storage {
                let get = |k: &str| s.get_string(k).and_then(|v| v.parse::<usize>().ok());
                app.theme = get("theme").filter(|&t| t < ui::THEMES.len()).unwrap_or(0);
                app.fmt = get("fmt").filter(|&f| f < 3).unwrap_or(0);
                app.enc = get("enc2").filter(|&e| e < util::ENC.len()).unwrap_or(0); // "enc2": chỉ số cũ (UTF-16, Latin-1) không còn hợp lệ
                app.bpr = get("bpr").filter(|n| (1..=64).contains(n)).unwrap_or(16);
                app.cols = get("cols").filter(|&c| c < 3).unwrap_or(0);
                app.hide_insp = s.get_string("hide_insp").is_some_and(|v| v == "true");
                app.hide_ent = s.get_string("hide_ent").is_some_and(|v| v == "true");
                app.recent = model::Recent::from_text(&s.get_string("recent").unwrap_or_default());
            }
            for p in std::env::args_os().skip(1) {
                app.add(p.into());
            }
            cc.egui_ctx.set_theme(ui::THEMES[app.theme].1);
            ui::apply(&cc.egui_ctx);
            add_fallback_font(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
}

// font mặc định của egui thiếu chữ tiếng Việt (ạ, ệ...): thêm Segoe UI của Windows làm dự phòng
fn add_fallback_font(ctx: &egui::Context) {
    let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let Ok(data) = std::fs::read(std::path::Path::new(&dir).join("Fonts").join("segoeui.ttf")) else { return };
    ctx.add_font(egui::epaint::text::FontInsert::new(
        "vi_fallback",
        egui::FontData::from_owned(data),
        [egui::FontFamily::Proportional, egui::FontFamily::Monospace]
            .map(|family| egui::epaint::text::InsertFontFamily { family, priority: egui::epaint::text::FontPriority::Lowest })
            .into(),
    ));
}

fn load_icon() -> egui::IconData {
    let img = image::load_from_memory_with_format(
        include_bytes!("../assets/logo/qdhex.ico"),
        image::ImageFormat::Ico,
    )
    .expect("Không đọc được icon")
    .into_rgba8();
    let (width, height) = img.dimensions();
    egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }
}
