use eframe::egui::{self, pos2, Align2, FontId, Rect, Sense, Vec2};

pub(crate) const MENU_W: f32 = 230.0;

pub(crate) fn bar_frame(ctx: &egui::Context, vy: i8) -> egui::Frame {
    egui::Frame::side_top_panel(&ctx.style()).inner_margin(egui::Margin::symmetric(8, vy))
}

// nút icon vuông, chỉ tô nền khi hover/nhấn; icon tint theo màu chữ nên đổi theo theme
pub(crate) fn tbtn(ui: &mut egui::Ui, src: egui::ImageSource<'static>, tip: &str, size: f32, isz: f32) -> bool {
    tbtn_en(ui, src, tip, size, isz, true)
}

// như tbtn; en = false: icon mờ, không hover/click (vẫn hiện tooltip)
pub(crate) fn tbtn_en(ui: &mut egui::Ui, src: egui::ImageSource<'static>, tip: &str, size: f32, isz: f32, en: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(size), if en { Sense::click() } else { Sense::hover() });
    let r = r.on_hover_text(tip);
    let v = ui.visuals();
    let fill = if !en {
        None
    } else if r.is_pointer_button_down_on() {
        Some(v.widgets.active.weak_bg_fill)
    } else if r.hovered() {
        Some(v.widgets.hovered.weak_bg_fill)
    } else {
        None
    };
    if let Some(c) = fill {
        ui.painter().rect_filled(rect, 5.0, c);
    }
    let tint = if en { v.text_color() } else { v.weak_text_color().gamma_multiply(0.5) };
    egui::Image::new(src)
        .tint(tint)
        .paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(isz)));
    en && r.clicked()
}

// vạch dọc ngăn nhóm trên toolbar / thanh tab
pub(crate) fn vsep(ui: &mut egui::Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::new(13.0, 20.0), Sense::hover());
    let c = ui.visuals().widgets.noninteractive.bg_stroke.color;
    ui.painter().vline(r.center().x, r.y_range(), egui::Stroke::new(1.0_f32, c));
}

// cố định bề rộng dropdown để canh phải phím tắt
pub(crate) fn menu_w(ui: &mut egui::Ui, w: f32) {
    ui.set_width(w);
    ui.spacing_mut().item_spacing.y = 1.0;
}

// một dòng menu: [icon] nhãn ........ phím tắt
pub(crate) fn mi(ui: &mut egui::Ui, ico: Option<egui::ImageSource<'static>>, text: &str, key: &str) -> bool {
    let w = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let v = ui.visuals();
    let hov = r.hovered();
    let (fg, dim) = if hov {
        (v.selection.stroke.color, v.selection.stroke.color.gamma_multiply(0.75))
    } else {
        (v.text_color(), v.weak_text_color())
    };
    let p = ui.painter();
    if hov {
        p.rect_filled(rect, 5.0, v.selection.bg_fill);
    }
    if let Some(src) = ico {
        egui::Image::new(src)
            .tint(fg)
            .paint_at(ui, Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0)));
    }
    p.text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(14.0), fg);
    if !key.is_empty() {
        p.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, key, FontId::proportional(13.0), dim);
    }
    let c = r.clicked();
    if c {
        ui.close_menu();
    }
    c
}

// dòng submenu trong dropdown: nhãn ..... giá trị ⏵
pub(crate) fn msub(ui: &mut egui::Ui, text: &str, val: &str, add: impl FnOnce(&mut egui::Ui)) {
    let (sel_bg, sel_fg, fg, dim) = {
        let v = ui.visuals();
        (v.selection.bg_fill, v.selection.stroke.color, v.text_color(), v.weak_text_color())
    };
    let r = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size.y = 30.0;
            let w = &mut ui.visuals_mut().widgets;
            w.open.weak_bg_fill = w.hovered.weak_bg_fill; // submenu đang mở, chuột ở trong nó
            for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                s.bg_stroke = egui::Stroke::NONE;
                s.expansion = 0.0;
                s.corner_radius = 5.0.into();
            }
            w.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
            (w.hovered.weak_bg_fill, w.active.weak_bg_fill, w.hovered.fg_stroke.color) = (sel_bg, sel_bg, sel_fg);
            ui.menu_button("", |ui| {
                menu_w(ui, 200.0);
                add(ui)
            })
            .response
        })
        .inner;
    let (f, d) = if r.hovered() { (sel_fg, sel_fg.gamma_multiply(0.75)) } else { (fg, dim) };
    let p = ui.painter();
    p.text(pos2(r.rect.left() + 36.0, r.rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(14.0), f);
    p.text(pos2(r.rect.right() - 26.0, r.rect.center().y), Align2::RIGHT_CENTER, val, FontId::proportional(13.0), d);
}

// vạch ngăn nhóm trong dropdown
pub(crate) fn msep(ui: &mut egui::Ui) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 9.0), Sense::hover());
    let c = ui.visuals().widgets.noninteractive.bg_stroke.color;
    ui.painter().hline(r.shrink2(Vec2::new(6.0, 0.0)).x_range(), r.center().y, egui::Stroke::new(1.0_f32, c));
}

// dòng chữ tĩnh trong dropdown (tiêu đề nhóm / thông tin)
pub(crate) fn mt(ui: &mut egui::Ui, text: &str, weak: bool) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
    let v = ui.visuals();
    let (c, z) = if weak { (v.weak_text_color(), 12.5) } else { (v.text_color(), 14.0) };
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(z), c);
}

// tab kết quả Find: (bấm chọn, bấm đóng)
pub(crate) fn rtab(ui: &mut egui::Ui, label: &str, on: bool, id: usize) -> (bool, bool) {
    let (selbg, selfg, hovbg, txt) = {
        let v = ui.visuals();
        (v.selection.bg_fill, v.selection.stroke.color, v.widgets.hovered.weak_bg_fill, v.text_color())
    };
    let fg = if on { selfg } else { txt };
    let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(14.0), fg);
    let (gw, gh) = (g.size().x, g.size().y);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(12.0 + gw + 6.0 + 20.0 + 4.0, 26.0), Sense::click());
    let xrect = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(20.0));
    let xr = ui.interact(xrect, ui.id().with(("rtx", id)), Sense::click());
    let p = ui.painter();
    if on {
        p.rect_filled(rect, 5.0, selbg);
    } else if r.hovered() || xr.hovered() {
        p.rect_filled(rect, 5.0, hovbg);
    }
    p.galley(pos2(rect.left() + 12.0, rect.center().y - gh / 2.0), g, fg);
    if xr.hovered() {
        p.rect_filled(xrect, 4.0, fg.gamma_multiply(0.18));
    }
    egui::Image::new(egui::include_image!("../../assets/icons/close.svg"))
        .tint(fg)
        .paint_at(ui, Rect::from_center_size(xrect.center(), Vec2::splat(12.0)));
    (r.clicked(), xr.clicked() || r.middle_clicked())
}

pub(crate) fn short(s: &str) -> String {
    if s.chars().count() > 24 { s.chars().take(23).chain("…".chars()).collect() } else { s.into() }
}

pub(crate) const THEMES: [(&str, egui::ThemePreference); 3] = [
    ("System", egui::ThemePreference::System),
    ("Light", egui::ThemePreference::Light),
    ("Dark", egui::ThemePreference::Dark),
];
