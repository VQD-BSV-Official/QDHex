use eframe::egui::{self, pos2, Align2, Color32, FontId, Key, Modifiers, Rect, Sense, Vec2};
use std::path::PathBuf;
use crate::util::{ENC, FMT, decode, inspect, off};
use crate::tab::Blk;
use crate::app::App;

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
    egui::Image::new(egui::include_image!("../icons/close.svg"))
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

impl eframe::App for App {
    // eframe tự gọi định kỳ và khi thoát (cần feature "persistence")
    fn save(&mut self, s: &mut dyn eframe::Storage) {
        s.set_string("theme", self.theme.to_string());
        s.set_string("fmt", self.fmt.to_string());
        s.set_string("enc", self.enc.to_string());
        s.set_string("hide_insp", self.hide_insp.to_string());
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let (mut open, mut save, mut sas, mut goto, mut cls, mut nw, mut exit) = (false, false, false, false, false, false, false);
        let (mut ff, mut f3n, mut f3p, mut pst) = (false, false, false, false);
        let (mut sall, mut sblk, mut del) = (false, false, false);
        let (mut dsk, mut img) = (false, false);
        let kb = ctx.wants_keyboard_input();
        ctx.input_mut(|i| {
            open = i.consume_key(Modifiers::COMMAND, Key::O);
            sas = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
            save = i.consume_key(Modifiers::COMMAND, Key::S);
            goto = i.consume_key(Modifiers::COMMAND, Key::G);
            cls = i.consume_key(Modifiers::COMMAND, Key::W);
            nw = i.consume_key(Modifiers::COMMAND, Key::N);
            ff = i.consume_key(Modifiers::COMMAND, Key::F);
            sblk = i.consume_key(Modifiers::COMMAND, Key::E);
            dsk = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::D);
            img = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::I);
            sall = !kb && i.consume_key(Modifiers::COMMAND, Key::A); // khi đang gõ trong ô nhập thì Ctrl+A là của ô đó
            f3p = i.consume_key(Modifiers::SHIFT, Key::F3);
            f3n = !f3p && i.consume_key(Modifiers::NONE, Key::F3);
            let n = self.tabs.len();
            if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) && n > 0 {
                self.cur = (self.cur + n - 1) % n;
            } else if i.consume_key(Modifiers::CTRL, Key::Tab) && n > 0 {
                self.cur = (self.cur + 1) % n;
            }
            if !kb {
                // Ctrl+Shift+Z phải xét trước Ctrl+Z vì Shift thừa vẫn khớp
                let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z) || i.consume_key(Modifiers::COMMAND, Key::Y);
                if let Some(t) = self.tabs.get_mut(self.cur) {
                    if redo {
                        t.redo();
                    } else if i.consume_key(Modifiers::COMMAND, Key::Z) {
                        t.undo();
                    }
                }
            }
        });
        // bấm X của cửa sổ khi còn thay đổi chưa lưu -> chặn lại và hỏi
        if ctx.input(|i| i.viewport().close_requested()) && !self.force && self.tabs.iter().any(|t| t.dirty()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.quit_ask = true;
        }
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for p in dropped.into_iter().filter(|p| p.is_file()) {
            self.add(p);
        }

        egui::TopBottomPanel::top("menu").frame(bar_frame(ctx, 3)).show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.menu_button("File", |ui| {
                    menu_w(ui, MENU_W);
                    nw |= mi(ui, Some(egui::include_image!("../icons/new.svg")), "New", "Ctrl+N");
                    open |= mi(ui, Some(egui::include_image!("../icons/open.svg")), "Open", "Ctrl+O");
                    dsk |= mi(ui, Some(egui::include_image!("../icons/disk.svg")), "Open disk…", "Ctrl+Shift+D");
                    img |= mi(ui, Some(egui::include_image!("../icons/image.svg")), "Open disk image…", "Ctrl+Shift+I");
                    save |= mi(ui, Some(egui::include_image!("../icons/save.svg")), "Save", "Ctrl+S");
                    sas |= mi(ui, Some(egui::include_image!("../icons/save.svg")), "Save As", "Ctrl+Shift+S");
                    msep(ui);
                    cls |= mi(ui, Some(egui::include_image!("../icons/close.svg")), "Close tab", "Ctrl+W");
                    msep(ui);
                    exit |= mi(ui, Some(egui::include_image!("../icons/exit.svg")), "Exit", "Alt+F4");
                });
                ui.menu_button("Edit", |ui| {
                    menu_w(ui, MENU_W);
                    if mi(ui, Some(egui::include_image!("../icons/undo.svg")), "Undo", "Ctrl+Z") {
                        if let Some(t) = self.tabs.get_mut(self.cur) {
                            t.undo();
                        }
                    }
                    if mi(ui, Some(egui::include_image!("../icons/redo.svg")), "Redo", "Ctrl+Y") {
                        if let Some(t) = self.tabs.get_mut(self.cur) {
                            t.redo();
                        }
                    }
                    msep(ui);
                    if mi(ui, Some(egui::include_image!("../icons/copy.svg")), "Copy hex", "Ctrl+C") {
                        if let Some(t) = self.tabs.get(self.cur) {
                            ctx.copy_text(t.copy());
                        }
                    }
                    pst |= mi(ui, Some(egui::include_image!("../icons/paste.svg")), "Paste hex", "Ctrl+V");
                    del |= mi(ui, None, "Delete", "Del");
                    msep(ui);
                    sall |= mi(ui, None, "Select all", "Ctrl+A");
                    sblk |= mi(ui, None, "Select block…", "Ctrl+E");
                    msep(ui);
                    ff |= mi(ui, Some(egui::include_image!("../icons/find.svg")), "Find…", "Ctrl+F");
                    f3n |= mi(ui, None, "Find next", "F3");
                    f3p |= mi(ui, None, "Find previous", "Shift+F3");
                    msep(ui);
                    goto |= mi(ui, Some(egui::include_image!("../icons/goto.svg")), "Go to", "Ctrl+G");
                });
                ui.menu_button("View", |ui| {
                    menu_w(ui, MENU_W);
                    mt(ui, "Theme", true);
                    for (i, n) in THEMES.iter().enumerate() {
                        let ico = (self.theme == i).then(|| egui::include_image!("../icons/check.svg"));
                        if mi(ui, ico, n.0, "") {
                            self.theme = i;
                            ui.ctx().set_theme(n.1);
                        }
                    }
                    msep(ui);
                    mt(ui, "Offset format", true);
                    for (i, f) in FMT.iter().enumerate() {
                        let ico = (self.fmt == i).then(|| egui::include_image!("../icons/check.svg"));
                        if mi(ui, ico, f.0, "") {
                            self.fmt = i;
                        }
                    }
                    msep(ui);
                    mt(ui, "Text encoding", true);
                    for (i, e) in ENC.iter().enumerate() {
                        let ico = (self.enc == i).then(|| egui::include_image!("../icons/check.svg"));
                        if mi(ui, ico, e.0, "") {
                            self.enc = i;
                        }
                    }
                    msep(ui);
                    let ico = (!self.hide_insp).then(|| egui::include_image!("../icons/check.svg"));
                    if mi(ui, ico, "Data inspector", "") {
                        self.hide_insp = !self.hide_insp;
                    }
                });
                ui.menu_button("Help", |ui| {
                    menu_w(ui, 190.0);
                    mt(ui, "QDHex", false);
                    mt(ui, concat!("Version ", env!("CARGO_PKG_VERSION")), true);
                });
            });
        });
        egui::TopBottomPanel::top("tool").frame(bar_frame(ctx, 5)).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                nw |= tbtn(ui, egui::include_image!("../icons/new.svg"), "New (Ctrl+N)", 30.0, 20.0);
                open |= tbtn(ui, egui::include_image!("../icons/open.svg"), "Open (Ctrl+O)", 30.0, 20.0);
                save |= tbtn(ui, egui::include_image!("../icons/save.svg"), "Save (Ctrl+S)", 30.0, 20.0);
                vsep(ui);
                dsk |= tbtn(ui, egui::include_image!("../icons/disk.svg"), "Open disk (Ctrl+Shift+D)", 30.0, 20.0);
                img |= tbtn(ui, egui::include_image!("../icons/image.svg"), "Open disk image (Ctrl+Shift+I)", 30.0, 20.0);
                vsep(ui);
                let (cu, cr, has) = self.tabs.get(self.cur).map_or((false, false, false), |t| (!t.undo.is_empty(), !t.redo.is_empty(), true));
                if tbtn_en(ui, egui::include_image!("../icons/undo.svg"), "Undo (Ctrl+Z)", 30.0, 20.0, cu) {
                    if let Some(t) = self.tabs.get_mut(self.cur) {
                        t.undo();
                    }
                }
                if tbtn_en(ui, egui::include_image!("../icons/redo.svg"), "Redo (Ctrl+Y)", 30.0, 20.0, cr) {
                    if let Some(t) = self.tabs.get_mut(self.cur) {
                        t.redo();
                    }
                }
                vsep(ui);
                if tbtn_en(ui, egui::include_image!("../icons/copy.svg"), "Copy hex (Ctrl+C)", 30.0, 20.0, has) {
                    if let Some(t) = self.tabs.get(self.cur) {
                        ctx.copy_text(t.copy());
                    }
                }
                pst |= tbtn_en(ui, egui::include_image!("../icons/paste.svg"), "Paste hex (Ctrl+V)", 30.0, 20.0, has);
                vsep(ui);
                goto |= tbtn(ui, egui::include_image!("../icons/goto.svg"), "Go to (Ctrl+G)", 30.0, 20.0);
                ff |= tbtn(ui, egui::include_image!("../icons/find.svg"), "Find (Ctrl+F)", 30.0, 20.0);
            });
        });
        let mut kill = None;
        if !self.tabs.is_empty() {
            egui::TopBottomPanel::top("tabs").frame(bar_frame(ctx, 4)).show(ctx, |ui| {
                egui::ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
                    ui.spacing_mut().interact_size.y = 26.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let (selbg, selfg, hovbg, txt) = {
                            let v = ui.visuals();
                            (v.selection.bg_fill, v.selection.stroke.color, v.widgets.hovered.weak_bg_fill, v.text_color())
                        };
                        for (i, t) in self.tabs.iter().enumerate() {
                            let on = i == self.cur;
                            let fg = if on { selfg } else { txt };
                            let dirty = t.dirty();
                            let g = ui.painter().layout_no_wrap(short(&t.name), FontId::proportional(14.0), fg);
                            let (gw, gh) = (g.size().x, g.size().y);
                            let w = 12.0 + gw + if dirty { 14.0 } else { 0.0 } + 6.0 + 20.0 + 4.0;
                            let (rect, r) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                            // nút x nằm trong tab, được thêm sau nên nhận click trước
                            let xrect = Rect::from_center_size(pos2(rect.right() - 14.0, rect.center().y), Vec2::splat(20.0));
                            let xr = ui.interact(xrect, ui.id().with(("tabx", i)), Sense::click());
                            let p = ui.painter();
                            if on {
                                p.rect_filled(rect, 5.0, selbg);
                            } else if r.hovered() || xr.hovered() {
                                p.rect_filled(rect, 5.0, hovbg);
                            }
                            let cy = rect.center().y;
                            p.galley(pos2(rect.left() + 12.0, cy - gh / 2.0), g, fg);
                            if dirty {
                                p.circle_filled(pos2(rect.left() + 12.0 + gw + 9.0, cy), 3.5, Color32::ORANGE);
                            }
                            if xr.hovered() {
                                p.rect_filled(xrect, 4.0, fg.gamma_multiply(0.18));
                            }
                            egui::Image::new(egui::include_image!("../icons/close.svg"))
                                .tint(fg)
                                .paint_at(ui, Rect::from_center_size(xrect.center(), Vec2::splat(12.0)));
                            if xr.clicked() || r.middle_clicked() {
                                kill = Some(i);
                            } else if r.clicked() {
                                self.cur = i;
                            }
                            r.on_hover_text(if t.untitled { t.name.clone() } else { t.path.display().to_string() });
                        }
                        vsep(ui);
                        if tbtn(ui, egui::include_image!("../icons/plus.svg"), "New tab (Ctrl+N)", 26.0, 16.0) {
                            nw = true;
                        }
                    });
                });
            });
        }
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if let Some(t) = self.tabs.get(self.cur) {
                    let kv = |ui: &mut egui::Ui, k: &str, v: String| {
                        ui.weak(k);
                        ui.label(v);
                    };
                    kv(ui, "Offset", format!("{}{}", FMT[self.fmt].2, off(t.sel, self.fmt, 1)));
                    if t.ss > 0 {
                        ui.separator();
                        kv(ui, "Sector", format!("{} (+0x{:X})", t.sel / t.ss, t.sel % t.ss));
                    }
                    if let Some(b) = t.byte(t.sel) {
                        for (k, v) in [("Hex", format!("{b:02X}")), ("Dec", b.to_string()), ("Bin", format!("{b:08b}"))] {
                            ui.separator();
                            kv(ui, k, v);
                        }
                    }
                    let n = t.sel.abs_diff(t.anc) + 1;
                    if n > 1 {
                        ui.separator();
                        kv(ui, "Selected", format!("{n} bytes"));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(format!("{} bytes", t.len));
                        if !t.rw {
                            ui.label("Read only");
                        }
                        if t.ss > 0 {
                            ui.label(format!("1 sector = {} bytes", t.ss));
                        }
                        if t.dirty() {
                            let (m, d, n) = (t.edit.len() as u64, t.dels.total(), t.ins.values().map(|b| b.len() as u64).sum::<u64>());
                            let txt = [(m, "modified"), (d, "deleted"), (n, "inserted")]
                                .iter()
                                .filter(|x| x.0 > 0)
                                .map(|x| format!("{} {}", x.0, x.1))
                                .collect::<Vec<_>>()
                                .join(" · ");
                            ui.colored_label(Color32::ORANGE, txt);
                        }
                        if let Some(i) = &t.info {
                            ui.weak(i);
                        }
                        if let Some(e) = t.err.as_ref().or(self.err.as_ref()) {
                            ui.colored_label(Color32::LIGHT_RED, e);
                        }
                        if let Some(n) = &t.note {
                            ui.colored_label(Color32::LIGHT_RED, n);
                        }
                    });
                } else if let Some(e) = &self.err {
                    ui.colored_label(Color32::LIGHT_RED, e);
                }
            });
        });

        if let Some(t) = self.tabs.get_mut(self.cur) {
            if t.step_finds() {
                ctx.request_repaint();
            }
        }
        if ff {
            self.find.open = true;
            self.find.focus = true;
        }
        if f3n || f3p {
            if self.find.text.is_empty() {
                self.find.open = true;
                self.find.focus = true;
            } else {
                self.find_cmd(false, f3p);
            }
        }
        if pst {
            let s = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok());
            if let (Some(s), Some(t)) = (s, self.tabs.get_mut(self.cur)) {
                t.paste_text(&s);
            }
        }

        // panel kết quả Find All: mỗi lần tìm là một tab, giữ lại làm lịch sử
        let mut jump: Option<(u64, u64)> = None;
        if self.tabs.get(self.cur).is_some_and(|t| !t.finds.is_empty()) {
            let (fmt, cur, enc) = (self.fmt, self.cur, self.enc);
            egui::TopBottomPanel::bottom("finds").resizable(true).default_height(170.0).min_height(90.0).show(ctx, |ui| {
                let Some(t) = self.tabs.get_mut(cur) else { return };
                let (mut pick, mut kill) = (None, None);
                egui::ScrollArea::horizontal().id_salt("ftabs").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        for (i, r) in t.finds.iter().enumerate() {
                            let c = if r.capped { "+" } else if !r.done { "…" } else { "" };
                            let (click, x) = rtab(ui, &format!("Find: {} ({}{c})", short(&r.label), r.hits.len()), i == t.fcur, i);
                            if x {
                                kill = Some(i);
                            } else if click {
                                pick = Some(i);
                            }
                        }
                    });
                });
                if let Some(i) = pick {
                    t.fcur = i;
                }
                if let Some(i) = kill {
                    t.finds.remove(i);
                    if i < t.fcur {
                        t.fcur -= 1;
                    }
                    t.fcur = t.fcur.min(t.finds.len().saturating_sub(1));
                }
                if t.finds.is_empty() {
                    return;
                }
                let fc = t.fcur.min(t.finds.len() - 1);
                let (n, plen, done) = (t.finds[fc].hits.len(), t.finds[fc].pat.b.len(), t.finds[fc].done);
                let m = plen.min(16);
                let font = FontId::monospace(13.0);
                let cw = ui.fonts(|f| f.glyph_width(&font, '0'));
                let hw = (m as f32 * 3.0 + 1.0) * cw;
                let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
                let dim = ui.visuals().weak_text_color();
                let (hp, hf) = (ui.painter(), FontId::proportional(13.0));
                for (x, name) in [(8.0, "Offset"), (130.0, "Hex"), (130.0 + hw + 16.0, "Text")] {
                    hp.text(pos2(hr.left() + x, hr.center().y), Align2::LEFT_CENTER, name, hf.clone(), dim);
                }
                if n == 0 && done {
                    ui.weak("No matches");
                }
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 22.0, n, |ui, range| {
                    for i in range {
                        let o = t.finds[fc].hits[i];
                        let on = t.finds[fc].sel == i;
                        let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
                        let v = ui.visuals();
                        let (selbg, selfg, hov, txt, dim) =
                            (v.selection.bg_fill, v.selection.stroke.color, v.widgets.hovered.weak_bg_fill, v.text_color(), v.weak_text_color());
                        let p = ui.painter_at(rect);
                        if on {
                            p.rect_filled(rect, 3.0, selbg);
                        } else if r.hovered() {
                            p.rect_filled(rect, 3.0, hov);
                        }
                        let (fg, fd) = if on { (selfg, selfg) } else { (txt, dim) };
                        let b = t.bytes(o, m);
                        let mut hex = b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ");
                        if plen > m {
                            hex.push_str(" …");
                        }
                        let asc: String = decode(&b, enc).into_iter().collect();
                        let cy = rect.center().y;
                        p.text(pos2(rect.left() + 8.0, cy), Align2::LEFT_CENTER, format!("{}{}", FMT[fmt].2, off(o, fmt, 8)), font.clone(), fd);
                        p.text(pos2(rect.left() + 130.0, cy), Align2::LEFT_CENTER, hex, font.clone(), fg);
                        p.text(pos2(rect.left() + 130.0 + hw + 16.0, cy), Align2::LEFT_CENTER, asc, font.clone(), fd);
                        if r.clicked() {
                            t.finds[fc].sel = i;
                            jump = Some((o, plen as u64));
                        }
                    }
                });
            });
        }
        if let Some((o, m)) = jump {
            if let Some(t) = self.tabs.get_mut(self.cur) {
                t.select_hit(o, m);
            }
        }

        // hộp thoại Find
        if self.find.open {
            let (mut keep, mut act) = (true, 0);
            let f = &mut self.find;
            egui::Window::new("Find")
                .open(&mut keep)
                .collapsible(false)
                .resizable(false)
                .default_pos(pos2(ctx.screen_rect().right() - 370.0, 130.0))
                .show(ctx, |ui| {
                    ui.set_width(300.0);
                    ui.weak("Search for");
                    let hint = if f.hex { "DE AD BE EF" } else { "text" };
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut f.text)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .hint_text(hint),
                    );
                    if std::mem::take(&mut f.focus) {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        act = 1;
                        r.request_focus();
                    }
                    ui.horizontal(|ui| {
                        ui.weak("Type");
                        ui.radio_value(&mut f.hex, true, "Hex");
                        ui.radio_value(&mut f.hex, false, "Text");
                    });
                    ui.horizontal(|ui| {
                        ui.weak("Direction");
                        ui.radio_value(&mut f.up, true, "Up");
                        ui.radio_value(&mut f.up, false, "Down");
                    });
                    ui.add_enabled(!f.hex, egui::Checkbox::new(&mut f.case, "Match case"));
                    ui.horizontal(|ui| {
                        if ui.button("Find Next").clicked() {
                            act = 1;
                        }
                        if ui.button("Find All").clicked() {
                            act = 2;
                        }
                    });
                    if let Some((m, bad)) = &f.msg {
                        if *bad {
                            ui.colored_label(Color32::LIGHT_RED, m);
                        } else {
                            ui.weak(m);
                        }
                    }
                });
            if act != 0 {
                self.find_cmd(act == 2, false);
            }
            self.find.open = keep && !ctx.input(|i| i.key_pressed(Key::Escape));
        }

        if open {
            if let Some(ps) = rfd::FileDialog::new().pick_files() {
                for p in ps {
                    self.add(p);
                }
            }
        }
        if dsk {
            self.disk = Some(crate::disk_ui::DiskDlg::new());
        }
        if img {
            self.pick_image();
        }
        self.disk_dialogs(ctx);
        if save || sas {
            let i = self.cur;
            if i < self.tabs.len() {
                if sas || self.tabs[i].untitled {
                    self.save_as(i);
                } else {
                    self.tabs[i].save();
                }
            }
        }
        if cls && !self.tabs.is_empty() {
            kill = Some(self.cur);
        }
        if let Some(i) = kill {
            self.req_close(i);
        }
        if nw {
            self.new_tab();
        }
        let (fl, fi) = (FMT[self.fmt].0, self.fmt);
        if let Some(t) = self.tabs.get_mut(self.cur) {
            if sall {
                t.select_all();
            }
            if del {
                t.delete(false);
            }
            if sblk && t.len > 0 && t.blk.is_none() {
                let lo = t.sel.min(t.anc);
                t.blk = Some(Blk { start: format!("0x{lo:X}"), end: false, val: (t.sel.abs_diff(t.anc) + 1).to_string(), focus: true });
            }
            if let Some(mut b) = t.blk.take() {
                let (mx, mut keep, mut ok, mut cancel) = (t.maxsel(), true, false, false);
                egui::Window::new("Select block").open(&mut keep).collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.set_width(260.0);
                    ui.weak("Start offset");
                    let r1 = ui.add(egui::TextEdit::singleline(&mut b.start).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
                    if std::mem::take(&mut b.focus) {
                        r1.request_focus();
                    }
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut b.end, true, "End offset");
                        ui.radio_value(&mut b.end, false, "Length");
                    });
                    let r2 = ui.add(egui::TextEdit::singleline(&mut b.val).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
                    match b.range(mx) {
                        Ok((s, e)) => ui.weak(format!("→ 0x{s:X} – 0x{e:X} · {} bytes. Accepts 0x1F, 0o17 or decimal.", e - s + 1)),
                        Err(m) => ui.colored_label(Color32::LIGHT_RED, m),
                    };
                    ok = (r1.lost_focus() || r2.lost_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.horizontal(|ui| {
                        ok |= ui.button("Select").clicked();
                        cancel = ui.button("Cancel").clicked();
                    });
                });
                keep &= !cancel;
                let done = ok && b.range(mx).map(|(s, e)| (t.anc, t.sel, t.nib, t.top) = (s, e, None, (s / 16).saturating_sub(1))).is_ok();
                if !done && keep && !ctx.input(|i| i.key_pressed(Key::Escape)) {
                    t.blk = Some(b);
                }
            }
            if goto {
                t.goto = Some(String::new());
            }
            if let Some(mut s) = t.goto.take() {
                let (mut keep, mut go, err) = (true, false, t.goto_err);
                egui::Window::new("Go to").open(&mut keep).collapsible(false).resizable(false).show(ctx, |ui| {
                    ui.weak(format!("{fl}  ·  0x…  0o…  +N  -N"));
                    let r = ui.add(egui::TextEdit::singleline(&mut s).hint_text("0x1F4A, 0o17, +16, -4"));
                    r.request_focus();
                    go = (r.lost_focus() || r.has_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
                    if err {
                        ui.colored_label(Color32::LIGHT_RED, "Invalid offset");
                    }
                });
                t.goto_err = false;
                if go {
                    t.fmt = fi;
                    if !t.jump(&s) {
                        t.goto_err = true;
                        t.goto = Some(s);
                    }
                } else if keep && !ctx.input(|i| i.key_pressed(Key::Escape)) {
                    t.goto = Some(s);
                }
            }
        }
        if let Some(i) = self.closing {
            match self.tabs.get(i).map(|t| t.name.clone()) {
                None => self.closing = None,
                Some(name) => {
                    let mut act = None;
                    egui::Window::new("Unsaved changes")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                        .show(ctx, |ui| {
                            ui.label(format!("Save changes to {name}?"));
                            ui.horizontal(|ui| {
                                for (k, t) in [(1, "Save"), (2, "Don't save"), (0, "Cancel")] {
                                    if ui.button(t).clicked() {
                                        act = Some(k);
                                    }
                                }
                            });
                        });
                    match act {
                        Some(1) => {
                            let ok = if self.tabs[i].untitled {
                                self.save_as(i)
                            } else {
                                self.tabs[i].save();
                                !self.tabs[i].dirty()
                            };
                            if ok {
                                self.close(i);
                                self.closing = None;
                            }
                        }
                        Some(2) => {
                            self.close(i);
                            self.closing = None;
                        }
                        Some(_) => self.closing = None,
                        None => {}
                    }
                }
            }
        }
        if exit {
            if self.tabs.iter().any(|t| t.dirty()) {
                self.quit_ask = true;
            } else {
                self.force = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if self.quit_ask {
            let mut act = None;
            egui::Window::new("Unsaved changes")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    let n = self.tabs.iter().filter(|t| t.dirty()).count();
                    ui.label(format!("{n} file(s) have unsaved changes. Exit anyway?"));
                    ui.horizontal(|ui| {
                        for (k, t) in [(1, "Save all"), (2, "Don't save"), (0, "Cancel")] {
                            if ui.button(t).clicked() {
                                act = Some(k);
                            }
                        }
                    });
                });
            match act {
                Some(1) => {
                    if self.save_all() {
                        self.force = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    self.quit_ask = false;
                }
                Some(2) => {
                    self.force = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    self.quit_ask = false;
                }
                Some(_) => self.quit_ask = false,
                None => {}
            }
        }
        if !self.hide_insp && !self.tabs.is_empty() {
            let d = self.tabs.get(self.cur).map(|t| t.bytes(t.sel, 8)).unwrap_or_default();
            let be = &mut self.be;
            egui::SidePanel::right("insp").resizable(false).exact_width(240.0).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.weak("Data inspector");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.selectable_value(be, true, "Big");
                        ui.selectable_value(be, false, "Little");
                    });
                });
                ui.separator();
                let (fg, dim, hov, w) = {
                    let v = ui.visuals();
                    (v.text_color(), v.weak_text_color(), v.widgets.hovered.weak_bg_fill, ui.available_width())
                };
                for (i, (k, v)) in inspect(&d, *be).into_iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 22.0), Sense::click());
                    let resp = resp.on_hover_text("Click to copy");
                    let p = ui.painter();
                    if resp.hovered() {
                        p.rect_filled(r, 3.0, hov);
                    } else if i & 1 == 1 {
                        p.rect_filled(r, 3.0, fg.gamma_multiply(0.04));
                    }
                    p.text(pos2(r.left() + 8.0, r.center().y), Align2::LEFT_CENTER, k, FontId::proportional(13.0), dim);
                    p.text(pos2(r.right() - 8.0, r.center().y), Align2::RIGHT_CENTER, &v, FontId::monospace(13.0), fg);
                    if resp.clicked() && v != "—" {
                        ui.ctx().copy_text(v);
                    }
                }
            });
        }
        let lock = self.closing.is_some() || self.quit_ask;
        egui::CentralPanel::default().show(ctx, |ui| match self.tabs.get_mut(self.cur) {
            Some(t) => {
                (t.fmt, t.enc) = (self.fmt, self.enc);
                t.grid(ui, lock);
                (self.fmt, self.enc) = (t.fmt, t.enc);
            }
            None => {
                ui.centered_and_justified(|ui| ui.weak("Ctrl+N new file  ·  Ctrl+O open  ·  or drop files here"));
            }
        });

        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let v = ctx.style().visuals.clone();
            let (r, c) = (ctx.screen_rect(), v.hyperlink_color);
            let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
            p.rect_filled(r, 0.0, c.gamma_multiply(0.18));
            let b = Rect::from_center_size(r.center(), Vec2::new(360.0, 150.0));
            p.rect_filled(b, 12.0, v.window_fill);
            let pts = [b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom(), b.left_top()];
            p.extend(egui::Shape::dashed_line(&pts, egui::Stroke::new(2.0_f32, c), 8.0, 6.0));
            p.text(b.center() - Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, "Drop files to open", FontId::proportional(18.0), c);
            p.text(b.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Each file opens in its own tab", FontId::proportional(13.0), v.weak_text_color());
        }
    }
}
