#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod model;
mod ui;
mod util;

use eframe::egui::{self, FontId, Vec2};
use app::App;

fn main() -> eframe::Result {
    let mut app = App::default();
    for p in std::env::args_os().skip(1) {
        app.add(p.into());
    }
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
            if let Some(s) = cc.storage {
                let get = |k: &str| s.get_string(k).and_then(|v| v.parse::<usize>().ok());
                app.theme = get("theme").filter(|&t| t < ui::THEMES.len()).unwrap_or(0);
                app.fmt = get("fmt").filter(|&f| f < 3).unwrap_or(0);
                app.enc = get("enc2").filter(|&e| e < util::ENC.len()).unwrap_or(0); // "enc2": chỉ số cũ (UTF-16, Latin-1) không còn hợp lệ
                app.hide_insp = s.get_string("hide_insp").is_some_and(|v| v == "true");
            }
            cc.egui_ctx.set_theme(ui::THEMES[app.theme].1);
            cc.egui_ctx.all_styles_mut(|s| {
                use egui::TextStyle::*;
                for (t, z) in [(Body, 14.0), (Button, 14.0), (Small, 12.5), (Heading, 18.0)] {
                    s.text_styles.insert(t, FontId::proportional(z));
                }
                s.spacing.item_spacing = Vec2::new(4.0, 4.0);
                s.spacing.button_padding = Vec2::new(12.0, 4.0);
                s.spacing.interact_size.y = 30.0;
                s.spacing.menu_margin = egui::Margin::same(6);
                let w = &mut s.visuals.widgets;
                for v in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                    v.corner_radius = egui::CornerRadius::same(5);
                }
            });
            Ok(Box::new(app))
        }),
    )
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
