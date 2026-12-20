use eframe::egui::{self, pos2, Align2, Color32, CornerRadius, FontFamily, FontId, Rect, Sense, Shadow, Stroke, TextStyle, Theme, Vec2};

pub(crate) const MENU_W: f32 = 270.0;

// ───────────── bảng màu ─────────────
#[derive(Clone, Copy)]
pub(crate) struct Pal {
    pub strip: Color32,     // thanh tab (tối nhất)
    pub bg: Color32,        // vùng hex / bảng kết quả
    pub panel: Color32,     // menu, toolbar, status, inspector
    pub raised: Color32,    // nút, hộp thoại
    pub hover: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub faint: Color32,     // byte 00
    pub accent: Color32,
    pub accent_bg: Color32,
    pub accent_fg: Color32,
    pub amber: Color32,     // byte đã sửa
    pub ctrl: Color32,      // byte điều khiển
    pub high: Color32,      // byte >= 0x80
    pub red: Color32,       // lỗi
}

const fn c(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub(crate) const DARK: Pal = Pal {
    strip: c(10, 13, 18),
    bg: c(15, 19, 26),
    panel: c(21, 26, 35),
    raised: c(28, 35, 48),
    hover: c(35, 44, 59),
    line: c(38, 47, 63),
    text: c(213, 219, 230),
    dim: c(124, 135, 153),
    faint: c(59, 68, 86),
    accent: c(79, 157, 255),
    accent_bg: c(28, 58, 102),
    accent_fg: c(169, 203, 255),
    amber: c(255, 180, 84),
    ctrl: c(195, 155, 240),
    high: c(79, 209, 197),
    red: c(255, 122, 133),
};

pub(crate) const LIGHT: Pal = Pal {
    strip: c(206, 210, 217),
    bg: c(229, 232, 237),
    panel: c(218, 222, 229),
    raised: c(237, 239, 243),
    hover: c(208, 214, 223),
    line: c(193, 199, 209),
    text: c(34, 40, 52),
    dim: c(88, 98, 116),
    faint: c(148, 156, 170),
    accent: c(40, 100, 210),
    accent_bg: c(190, 208, 242),
    accent_fg: c(24, 70, 166),
    amber: c(160, 94, 0),
    ctrl: c(124, 56, 176),
    high: c(6, 120, 110),
    red: c(186, 36, 50),
};

impl Pal {
    pub fn of(dark: bool) -> Pal {
        if dark { DARK } else { LIGHT }
    }
}

pub(crate) fn pal(ui: &egui::Ui) -> Pal {
    Pal::of(ui.visuals().dark_mode)
}

pub(crate) const THEMES: [(&str, egui::ThemePreference); 3] = [
    ("System", egui::ThemePreference::System),
    ("Light", egui::ThemePreference::Light),
    ("Dark", egui::ThemePreference::Dark),
];

// áp style cho cả hai theme (cùng cỡ chữ / khoảng cách như bản cũ)
pub(crate) fn apply(ctx: &egui::Context) {
    for (th, p) in [(Theme::Dark, DARK), (Theme::Light, LIGHT)] {
        ctx.style_mut_of(th, |s| {
            for (t, z) in [(TextStyle::Body, 14.0), (TextStyle::Button, 14.0), (TextStyle::Small, 12.5), (TextStyle::Heading, 17.0)] {
                s.text_styles.insert(t, FontId::proportional(z));
            }
            s.text_styles.insert(TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace));
            s.spacing.item_spacing = Vec2::new(6.0, 4.0);
            s.spacing.button_padding = Vec2::new(12.0, 5.0);
            s.spacing.interact_size.y = 30.0;
            s.spacing.menu_margin = egui::Margin::same(6);
            s.spacing.window_margin = egui::Margin::same(14);

            let dark = th == Theme::Dark;
            let v = &mut s.visuals;
            v.panel_fill = p.panel;
            v.window_fill = p.raised;
            v.extreme_bg_color = p.bg;
            v.faint_bg_color = p.panel;
            v.window_stroke = Stroke::new(1.0_f32, p.line);
            v.window_corner_radius = CornerRadius::same(12);
            v.menu_corner_radius = CornerRadius::same(10);
            let sh = |blur: u8, a: u8| Shadow { offset: [0, 8], blur, spread: 0, color: Color32::from_black_alpha(if dark { a } else { a / 3 }) };
            v.window_shadow = sh(32, 140);
            v.popup_shadow = sh(22, 120);
            v.selection.bg_fill = p.accent_bg;
            v.selection.stroke = Stroke::new(1.0_f32, p.accent_fg);
            v.hyperlink_color = p.accent;

            let w = &mut v.widgets;
            w.noninteractive.bg_fill = p.panel;
            w.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.line);
            w.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
            for (st, fill, stroke) in [
                (&mut w.inactive, p.raised, p.line),
                (&mut w.hovered, p.hover, p.accent.gamma_multiply(0.6)),
                (&mut w.active, p.accent_bg, p.accent),
                (&mut w.open, p.hover, p.line),
            ] {
                st.bg_fill = fill;
                st.weak_bg_fill = fill;
                st.bg_stroke = Stroke::new(1.0_f32, stroke);
                st.fg_stroke = Stroke::new(1.0_f32, p.text);
                st.corner_radius = CornerRadius::same(7);
                st.expansion = 0.0;
            }
        });
    }
}

pub(crate) fn bar(p: &Pal, vy: i8) -> egui::Frame {
    egui::Frame::new().fill(p.panel).inner_margin(egui::Margin::symmetric(10, vy))
}

// ───────────── toolbar ─────────────
// nút icon vuông; `on` = đang bật (vd. hộp Find đang mở); `en` = false: mờ, không bấm được
pub(crate) fn tbtn(ui: &mut egui::Ui, src: egui::ImageSource<'static>, tip: &str, on: bool, en: bool) -> bool {
    let p = pal(ui);
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(32.0), if en { Sense::click() } else { Sense::hover() });
    let r = r.on_hover_text(tip);
    let fill = match () {
        _ if !en => None,
        _ if r.is_pointer_button_down_on() => Some(p.accent_bg),
        _ if on => Some(p.accent_bg),
        _ if r.hovered() => Some(p.hover),
        _ => None,
    };
    if let Some(f) = fill {
        ui.painter().rect_filled(rect, 8.0, f);
    }
    let tint = if !en { p.faint } else if on { p.accent_fg } else { p.text };
    egui::Image::new(src).tint(tint).paint_at(ui, Rect::from_center_size(rect.center(), Vec2::splat(18.0)));
    en && r.clicked()
}

pub(crate) fn vsep(ui: &mut egui::Ui) {
    let p = pal(ui);
    let (r, _) = ui.allocate_exact_size(Vec2::new(11.0, 18.0), Sense::hover());
    ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0_f32, p.line));
}

// ───────────── menu dropdown ─────────────
pub(crate) fn menu_w(ui: &mut egui::Ui, w: f32) {
    ui.set_width(w);
    ui.spacing_mut().item_spacing.y = 1.0;
}

pub(crate) fn mi(ui: &mut egui::Ui, ico: Option<egui::ImageSource<'static>>, text: &str, key: &str) -> bool {
    let p = pal(ui);
    let w = ui.available_width();
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    let hov = r.hovered();
    let (fg, dim) = if hov { (p.accent_fg, p.accent_fg.gamma_multiply(0.7)) } else { (p.text, p.dim) };
    if hov {
        ui.painter().rect_filled(rect, 6.0, p.accent_bg);
    }
    if let Some(src) = ico {
        egui::Image::new(src).tint(fg).paint_at(ui, Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0)));
    }
    let pt = ui.painter();
    pt.text(pos2(rect.left() + 36.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(14.0), fg);
    if !key.is_empty() {
        pt.text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, key, FontId::proportional(12.5), dim);
    }
    let click = r.clicked();
    if click {
        ui.close_menu();
    }
    click
}

// dòng submenu: nhãn ..... giá trị ⏵
pub(crate) fn msub(ui: &mut egui::Ui, text: &str, val: &str, add: impl FnOnce(&mut egui::Ui)) {
    let p = pal(ui);
    let r = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size.y = 30.0;
            let w = &mut ui.visuals_mut().widgets;
            for s in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                s.bg_stroke = Stroke::NONE;
                s.expansion = 0.0;
                s.corner_radius = CornerRadius::same(6);
            }
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            w.open.weak_bg_fill = p.accent_bg;
            w.hovered.weak_bg_fill = p.accent_bg;
            w.active.weak_bg_fill = p.accent_bg;
            ui.menu_button("", |ui| {
                menu_w(ui, 200.0);
                add(ui)
            })
            .response
        })
        .inner;
    let (f, d) = if r.hovered() { (p.accent_fg, p.accent_fg.gamma_multiply(0.7)) } else { (p.text, p.dim) };
    let pt = ui.painter();
    pt.text(pos2(r.rect.left() + 36.0, r.rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(14.0), f);
    pt.text(pos2(r.rect.right() - 26.0, r.rect.center().y), Align2::RIGHT_CENTER, val, FontId::proportional(12.5), d);
}

pub(crate) fn msep(ui: &mut egui::Ui) {
    let p = pal(ui);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 9.0), Sense::hover());
    ui.painter().hline(r.shrink2(Vec2::new(8.0, 0.0)).x_range(), r.center().y, Stroke::new(1.0_f32, p.line));
}

pub(crate) fn mt(ui: &mut egui::Ui, text: &str, weak: bool) {
    let p = pal(ui);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
    let (col, z) = if weak { (p.dim, 12.5) } else { (p.text, 14.0) };
    ui.painter().text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, text, FontId::proportional(z), col);
}

// ───────────── tab ─────────────
// folder = true: tab kiểu thư mục dính liền vùng hex (thanh tab file); false: viên thuốc (tab kết quả Find)
// trả về (bấm chọn, bấm đóng)
// tip rỗng = không tooltip
pub(crate) fn tab(ui: &mut egui::Ui, label: &str, on: bool, dirty: bool, id: usize, folder: bool, tip: &str) -> (bool, bool) {
    let p = pal(ui);
    let fg = if on { if folder { p.text } else { p.accent_fg } } else { p.dim };
    let g = ui.painter().layout_no_wrap(label.to_owned(), FontId::proportional(14.0), fg);
    let (gw, gh) = (g.size().x, g.size().y);
    let h = if folder { 32.0 } else { 28.0 };
    let w = 14.0 + gw + if dirty { 16.0 } else { 0.0 } + 8.0 + 20.0 + 6.0;
    let (rect, r) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let r = if tip.is_empty() { r } else { r.on_hover_text(tip) };
    let xrect = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), Vec2::splat(20.0));
    let xr = ui.interact(xrect, ui.id().with(("tabx", id, folder)), Sense::click());
    let pt = ui.painter();
    let top = CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 };
    if folder {
        if on {
            pt.rect_filled(rect, top, p.bg);
            pt.rect_filled(Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.5)), CornerRadius { nw: 9, ne: 9, sw: 0, se: 0 }, p.accent);
        } else if r.hovered() || xr.hovered() {
            pt.rect_filled(rect, top, p.hover.gamma_multiply(0.6));
        }
    } else if on {
        pt.rect_filled(rect, 8.0, p.accent_bg);
    } else if r.hovered() || xr.hovered() {
        pt.rect_filled(rect, 8.0, p.hover);
    }
    let cy = rect.center().y + if folder { 1.0 } else { 0.0 };
    pt.galley(pos2(rect.left() + 14.0, cy - gh / 2.0), g, fg);
    if dirty {
        pt.circle_filled(pos2(rect.left() + 14.0 + gw + 10.0, cy), 3.5, p.amber);
    }
    let xc = pos2(xrect.center().x, cy);
    if xr.hovered() {
        pt.rect_filled(Rect::from_center_size(xc, Vec2::splat(20.0)), 5.0, fg.gamma_multiply(0.18));
    }
    let xt = if on || r.hovered() || xr.hovered() { fg } else { fg.gamma_multiply(0.55) };
    egui::Image::new(egui::include_image!("../../assets/icons/close.svg")).tint(xt).paint_at(ui, Rect::from_center_size(xc, Vec2::splat(12.0)));
    (r.clicked() && !xr.clicked(), xr.clicked() || r.middle_clicked())
}

// ───────────── điều khiển nhỏ ─────────────
// nút bấm: primary = nền accent
pub(crate) fn pbtn(ui: &mut egui::Ui, text: &str, primary: bool) -> bool {
    let p = pal(ui);
    let g = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(14.0), p.text);
    let (rect, r) = ui.allocate_exact_size(Vec2::new((g.size().x + 32.0).max(96.0), 32.0), Sense::click());
    let (fill, fg, stroke) = if primary {
        let f = if r.is_pointer_button_down_on() { p.accent.gamma_multiply(0.8) } else if r.hovered() { p.accent.gamma_multiply(1.0) } else { p.accent.gamma_multiply(0.92) };
        (f, if ui.visuals().dark_mode { c(8, 16, 30) } else { Color32::WHITE }, Stroke::NONE)
    } else {
        (if r.hovered() { p.hover } else { p.raised }, p.text, Stroke::new(1.0_f32, if r.hovered() { p.accent.gamma_multiply(0.6) } else { p.line }))
    };
    let pt = ui.painter();
    pt.rect_filled(rect, 8.0, fill);
    pt.rect_stroke(rect, 8.0, stroke, egui::StrokeKind::Inside);
    pt.text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(14.0), fg);
    r.clicked()
}

// điều khiển phân đoạn (thay cho radio); trả về true nếu đổi
pub(crate) fn seg(ui: &mut egui::Ui, id: &str, opts: &[&str], cur: &mut usize) -> bool {
    let p = pal(ui);
    let font = FontId::proportional(13.0);
    let ws: Vec<f32> = opts.iter().map(|o| ui.painter().layout_no_wrap((*o).into(), font.clone(), p.text).size().x + 22.0).collect();
    let total = ws.iter().sum::<f32>() + 4.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(total, 28.0), Sense::hover());
    ui.painter().rect_filled(rect, 8.0, p.strip);
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0_f32, p.line), egui::StrokeKind::Inside);
    let (mut x, mut changed) = (rect.left() + 2.0, false);
    for (i, o) in opts.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 2.0), Vec2::new(ws[i], 24.0));
        let resp = ui.interact(r, ui.id().with((id, i)), Sense::click());
        let on = *cur == i;
        if on {
            ui.painter().rect_filled(r, 6.0, p.accent_bg);
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 6.0, p.hover);
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, o, font.clone(), if on { p.accent_fg } else { p.dim });
        if resp.clicked() && !on {
            *cur = i;
            changed = true;
        }
        x += ws[i];
    }
    changed
}

pub(crate) fn short(s: &str) -> String {
    if s.chars().count() > 24 { s.chars().take(23).chain("…".chars()).collect() } else { s.into() }
}

pub(crate) fn caption(ui: &mut egui::Ui, text: &str) {
    let p = pal(ui);
    ui.label(egui::RichText::new(text).size(11.5).color(p.dim).extra_letter_spacing(0.8));
}

// checkbox vuông bo nhẹ; en = false: mờ, không bấm được
pub(crate) fn chk(ui: &mut egui::Ui, on: &mut bool, text: &str, en: bool) {
    let p = pal(ui);
    let g = ui.painter().layout_no_wrap(text.to_owned(), FontId::proportional(14.0), p.text);
    let (rect, r) = ui.allocate_exact_size(Vec2::new(16.0 + 8.0 + g.size().x + 6.0, 26.0), if en { Sense::click() } else { Sense::hover() });
    if en && r.clicked() {
        *on = !*on;
    }
    let a = if en { 1.0 } else { 0.45 };
    let bx = Rect::from_min_size(pos2(rect.left(), rect.center().y - 8.0), Vec2::splat(16.0));
    let pt = ui.painter();
    if *on {
        pt.rect_filled(bx, 5.0, p.accent.gamma_multiply(a));
        let k = if ui.visuals().dark_mode { c(8, 16, 30) } else { Color32::WHITE };
        let s = Stroke::new(2.0_f32, k.gamma_multiply(a));
        pt.line_segment([pos2(bx.left() + 4.0, bx.center().y), pos2(bx.left() + 7.0, bx.bottom() - 4.5)], s);
        pt.line_segment([pos2(bx.left() + 7.0, bx.bottom() - 4.5), pos2(bx.right() - 3.5, bx.top() + 4.5)], s);
    } else {
        pt.rect_filled(bx, 5.0, p.strip.gamma_multiply(a));
        pt.rect_stroke(bx, 5.0, Stroke::new(1.0_f32, if en && r.hovered() { p.accent } else { p.faint.gamma_multiply(a * 1.6) }), egui::StrokeKind::Inside);
    }
    pt.text(pos2(bx.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, text, FontId::proportional(14.0), if en { p.text } else { p.dim.gamma_multiply(a) });
}
