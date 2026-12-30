use eframe::egui::{self, pos2, Align, Align2, FontId, Frame, Key, Layout, Margin, Modifiers, Rect, RichText, Sense, Stroke, TextStyle, Vec2};
use std::path::PathBuf;
use crate::util::{BPR, COLS, ENC, FMT, compact_float, decode, inspect, off};
use crate::app::{After, App};

const CTX: usize = 3; // số byte hiện thêm trước và sau mỗi kết quả Find All
pub(crate) mod dialogs;
pub(crate) mod compare;
pub(crate) mod disk;
pub(crate) mod entropy;
mod recent;
mod grid;
mod widgets;

use dialogs::{export, select_block::{self, Blk}};
use widgets::{MENU_W, Pal, bar, caption, chk, menu_w, mi, msep, msub, pbtn, seg, short, tab, tbtn, vsep};
pub(crate) use widgets::{apply, THEMES};

// nhóm chữ số theo nghìn: 82134 -> "82,134"
fn grp(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

// một cặp nhãn / giá trị trên thanh trạng thái
fn kv(ui: &mut egui::Ui, p: &Pal, k: &str, v: String) {
    ui.label(RichText::new(k).size(12.5).color(p.dim));
    ui.label(RichText::new(v).monospace().size(12.5).color(p.text));
}

const PICKS_W: f32 = 260.0; // bề ngang cần cho ô số byte và nút chọn cột

const PAYPAL: &str = "https://paypal.me/QDaiDev08";

impl App {
    fn about_dialog(&mut self, ctx: &egui::Context, dim: egui::Color32) {
        let (mut open, mut close) = (true, ctx.input(|i| i.key_pressed(Key::Escape)));
        egui::Window::new("About QDHex").open(&mut open).collapsible(false).resizable(false).vscroll(true).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
            ui.set_width(360.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Image::new(egui::include_image!("../../assets/logo/qdhex.svg")).fit_to_exact_size(Vec2::splat(72.0)));
                ui.label(RichText::new("QDHex").size(22.0).strong());
                ui.label(RichText::new(concat!("Version ", env!("CARGO_PKG_VERSION"))).color(dim));
                ui.label("Hex viewer and editor");
            });
            ui.separator();
            for s in ["Edit files with Paste Write and Undo/Redo", "Open disks, partitions and disk images", "Find and compare files", "Data inspector and entropy bar"] {
                ui.label(format!("•  {s}"));
            }
            ui.separator();
            ui.label("Author: Vũ Quang Đại");
            ui.label("Email: QDai.Dev08@gmail.com");
            ui.label("License: MIT / Apache-2.0");
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("If QDHex helps you, you can support its development.").color(dim));
                let b = egui::Button::new(RichText::new("Donate with PayPal").strong().color(egui::Color32::WHITE))
                    .fill(egui::Color32::from_rgb(0, 112, 186))
                    .min_size(Vec2::new(220.0, 32.0));
                if ui.add(b).on_hover_text(PAYPAL).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(PAYPAL));
                }
                ui.add_space(6.0);
            });
            ui.horizontal(|ui| {
                if ui.button("Copy info").clicked() {
                    ui.ctx().copy_text(format!("QDHex {} ({} {})", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| close |= ui.button("Close").clicked());
            });
        });
        self.about = open && !close;
    }

    // ô "Bytes per row" và nút H + T | Hex | Text, căn phải
    fn view_picks(&mut self, ui: &mut egui::Ui) {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                seg(ui, "cols", &["H + T", "Hex", "Text"], &mut self.cols);
                ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.menu_button(format!("{} bytes ⏷", self.bpr), |ui| {
                    menu_w(ui, MENU_W);
                    for n in BPR {
                        let ico = (self.bpr == n).then(|| egui::include_image!("../../assets/icons/check.svg"));
                        if mi(ui, ico, &n.to_string(), "") {
                            self.bpr = n;
                        }
                    }
                    msep(ui);
                    if mi(ui, None, "Custom…", "") {
                        self.bpr_dlg = Some(self.bpr.to_string());
                    }
                }).response.on_hover_text("Bytes per row");
                });
    }
}

impl eframe::App for App {
    // eframe tự gọi định kỳ và khi thoát (cần feature "persistence")
    fn save(&mut self, s: &mut dyn eframe::Storage) {
        s.set_string("theme", self.theme.to_string());
        s.set_string("fmt", self.fmt.to_string());
        s.set_string("enc2", self.enc.to_string());
        s.set_string("bpr", self.bpr.to_string());
        s.set_string("cols", self.cols.to_string());
        s.set_string("hide_insp", self.hide_insp.to_string());
        s.set_string("hide_ent", self.hide_ent.to_string());
        for i in 0..self.tabs.len() {
            self.remember(i);
        }
        s.set_string("recent", self.recent.to_text());
    }

    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        self.job_filter(raw);
    }

    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let (mut open, mut save, mut sas, mut goto, mut cls, mut nw, mut exit) = (false, false, false, false, false, false, false);
        let (mut ff, mut f3n, mut f3p, mut pst, mut pw) = (false, false, false, false, false);
        let asc = self.tabs.get(self.cur).is_some_and(|t| t.ascii);
        let (mut sall, mut sblk, mut del) = (false, false, false);
        let (mut dsk, mut img) = (false, false);
        let (mut mk, mut mstep) = (false, None);
        let mut cmp_open = false;
        let mut xp = false;
        self.job_step(ctx);
        let kb = ctx.wants_keyboard_input();
        ctx.input_mut(|i| {
            open = i.consume_key(Modifiers::COMMAND, Key::O);
            sas = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::S);
            save = i.consume_key(Modifiers::COMMAND, Key::S);
            goto = i.consume_key(Modifiers::COMMAND, Key::G);
            cls = i.consume_key(Modifiers::COMMAND, Key::W);
            nw = i.consume_key(Modifiers::COMMAND, Key::N);
            ff = i.consume_key(Modifiers::COMMAND, Key::F);
            xp = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::E); // phải trước Ctrl+E
            sblk = i.consume_key(Modifiers::COMMAND, Key::E);
            cmp_open = i.consume_key(Modifiers::COMMAND, Key::K);
            dsk = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::D);
            img = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::I);
            sall = !kb && i.consume_key(Modifiers::COMMAND, Key::A); // khi đang gõ trong ô nhập thì Ctrl+A là của ô đó
            f3p = i.consume_key(Modifiers::SHIFT, Key::F3);
            f3n = !f3p && i.consume_key(Modifiers::NONE, Key::F3);
            let n = self.tabs.len();
            if i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::Tab) && n > 0 {
                self.cur = (self.cur + n - 1) % n;
                self.cmp_on = None;
            } else if i.consume_key(Modifiers::CTRL, Key::Tab) && n > 0 {
                self.cur = (self.cur + 1) % n;
                self.cmp_on = None;
            }
            if !kb {
                mk = i.consume_key(Modifiers::COMMAND, Key::D);
                if i.consume_key(Modifiers::SHIFT, Key::F2) {
                    mstep = Some(true);
                } else if i.consume_key(Modifiers::NONE, Key::F2) {
                    mstep = Some(false);
                }
                pw = i.consume_key(Modifiers::COMMAND, Key::B); // Paste Write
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

        let p = Pal::of(ctx.style().visuals.dark_mode);
        egui::TopBottomPanel::top("menu").frame(bar(&p, 3)).show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.spacing_mut().button_padding = Vec2::new(10.0, 4.0);
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.menu_button("File", |ui| {
                    menu_w(ui, MENU_W);
                    nw |= mi(ui, Some(egui::include_image!("../../assets/icons/new.svg")), "New", "Ctrl+N");
                    open |= mi(ui, Some(egui::include_image!("../../assets/icons/open.svg")), "Open", "Ctrl+O");
                    dsk |= mi(ui, Some(egui::include_image!("../../assets/icons/disk.svg")), "Open disk…", "Ctrl+Shift+D");
                    img |= mi(ui, Some(egui::include_image!("../../assets/icons/image.svg")), "Open disk image…", "Ctrl+Shift+I");
                    save |= mi(ui, Some(egui::include_image!("../../assets/icons/save.svg")), "Save", "Ctrl+S");
                    sas |= mi(ui, Some(egui::include_image!("../../assets/icons/save.svg")), "Save As", "Ctrl+Shift+S");
                    xp |= mi(ui, Some(egui::include_image!("../../assets/icons/export.svg")), "Export…", "Ctrl+Shift+E");
                    msep(ui);
                    cls |= mi(ui, Some(egui::include_image!("../../assets/icons/close.svg")), "Close tab", "Ctrl+W");
                    msep(ui);
                    msub(ui, "Recent", "", |ui| {
                        menu_w(ui, 420.0);
                        self.recent_list(ui);
                    });
                    msep(ui);
                    exit |= mi(ui, Some(egui::include_image!("../../assets/icons/exit.svg")), "Exit", "Alt+F4");
                });
                ui.menu_button("Edit", |ui| {
                    menu_w(ui, MENU_W);
                    if mi(ui, Some(egui::include_image!("../../assets/icons/undo.svg")), "Undo", "Ctrl+Z") {
                        if let Some(t) = self.tabs.get_mut(self.cur) {
                            t.undo();
                        }
                    }
                    if mi(ui, Some(egui::include_image!("../../assets/icons/redo.svg")), "Redo", "Ctrl+Y") {
                        if let Some(t) = self.tabs.get_mut(self.cur) {
                            t.redo();
                        }
                    }
                    msep(ui);
                    if mi(ui, Some(egui::include_image!("../../assets/icons/copy.svg")), if asc { "Copy text" } else { "Copy hex" }, "Ctrl+C") {
                        if let Some(t) = self.tabs.get_mut(self.cur) {
                            ctx.copy_text(t.copy());
                        }
                    }
                    if mi(ui, None, "Copy offset", "Ctrl+Shift+C") {
                        if let Some(t) = self.tabs.get(self.cur) {
                            ctx.copy_text(t.offset_text());
                        }
                    }
                    if mi(ui, None, "Cut", "Ctrl+X") && self.cmp_on.is_none() {
                        if let Some(s) = self.tabs.get_mut(self.cur).and_then(|t| t.cut()) {
                            ctx.copy_text(s);
                        }
                    }
                    pst |= mi(ui, Some(egui::include_image!("../../assets/icons/paste.svg")), if asc { "Paste text" } else { "Paste hex" }, "Ctrl+V");
                    pw |= mi(ui, Some(egui::include_image!("../../assets/icons/paste.svg")), "Paste Write", "Ctrl+B");
                    del |= mi(ui, None, "Delete", "Del");
                    msep(ui);
                    sall |= mi(ui, None, "Select all", "Ctrl+A");
                    sblk |= mi(ui, None, "Select block…", "Ctrl+E");
                });
                ui.menu_button("Search", |ui| {
                    menu_w(ui, MENU_W);
                    ff |= mi(ui, Some(egui::include_image!("../../assets/icons/find.svg")), "Find…", "Ctrl+F");
                    f3n |= mi(ui, None, "Find next", "F3");
                    f3p |= mi(ui, None, "Find previous", "Shift+F3");
                    msep(ui);
                    mk |= mi(ui, None, "Toggle bookmark", "Ctrl+D");
                    if mi(ui, None, "Next bookmark", "F2") {
                        mstep = Some(false);
                    }
                    msep(ui);
                    goto |= mi(ui, Some(egui::include_image!("../../assets/icons/goto.svg")), "Go to", "Ctrl+G");
                });
                ui.menu_button("Analyze", |ui| {
                    menu_w(ui, MENU_W);
                    cmp_open |= mi(ui, Some(egui::include_image!("../../assets/icons/compare.svg")), "Compare files…", "Ctrl+K");
                });
                ui.menu_button("View", |ui| {
                    menu_w(ui, MENU_W);
                    msub(ui, "Theme", THEMES[self.theme].0, |ui| {
                        for (i, n) in THEMES.iter().enumerate() {
                            let ico = (self.theme == i).then(|| egui::include_image!("../../assets/icons/check.svg"));
                            if mi(ui, ico, n.0, "") {
                                self.theme = i;
                                ui.ctx().set_theme(n.1);
                            }
                        }
                    });
                    msub(ui, "Offset format", FMT[self.fmt].0, |ui| {
                        for (i, f) in FMT.iter().enumerate() {
                            let ico = (self.fmt == i).then(|| egui::include_image!("../../assets/icons/check.svg"));
                            if mi(ui, ico, f.0, "") {
                                self.fmt = i;
                            }
                        }
                    });
                    msub(ui, "Text encoding", ENC[self.enc].1, |ui| {
                        for (i, e) in ENC.iter().enumerate() {
                            let ico = (self.enc == i).then(|| egui::include_image!("../../assets/icons/check.svg"));
                            if mi(ui, ico, e.0, "") {
                                self.enc = i;
                            }
                        }
                    });
                    msub(ui, "Bytes per row", &self.bpr.to_string(), |ui| {
                        for n in BPR {
                            let ico = (self.bpr == n).then(|| egui::include_image!("../../assets/icons/check.svg"));
                            if mi(ui, ico, &n.to_string(), "") {
                                self.bpr = n;
                            }
                        }
                        msep(ui);
                        let ico = (!BPR.contains(&self.bpr)).then(|| egui::include_image!("../../assets/icons/check.svg"));
                        if mi(ui, ico, "Custom…", "") {
                            self.bpr_dlg = Some(self.bpr.to_string());
                        }
                    });
                    msub(ui, "Show columns", COLS[self.cols], |ui| {
                        for (i, n) in COLS.iter().enumerate() {
                            let ico = (self.cols == i).then(|| egui::include_image!("../../assets/icons/check.svg"));
                            if mi(ui, ico, n, "") {
                                self.cols = i;
                            }
                        }
                    });
                    msep(ui);
                    let ico = (!self.hide_ent).then(|| egui::include_image!("../../assets/icons/check.svg"));
                    if mi(ui, ico, "Entropy bar", "") {
                        self.hide_ent = !self.hide_ent;
                    }
                    let ico = (!self.hide_insp).then(|| egui::include_image!("../../assets/icons/check.svg"));
                    if mi(ui, ico, "Data inspector", "") {
                        self.hide_insp = !self.hide_insp;
                    }
                });
                ui.menu_button("Help", |ui| {
                    menu_w(ui, MENU_W);
                    if mi(ui, None, "About QDHex…", "") {
                        self.about = true;
                    }
                });
            });
        });
        let goto_on = self.tabs.get(self.cur).is_some_and(|t| t.goto.is_some());
        egui::TopBottomPanel::top("tool").frame(bar(&p, 5)).show(ctx, |ui| {
            let mut wrap = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                nw |= tbtn(ui, egui::include_image!("../../assets/icons/new.svg"), "New (Ctrl+N)", false, true);
                open |= tbtn(ui, egui::include_image!("../../assets/icons/open.svg"), "Open (Ctrl+O)", false, true);
                save |= tbtn(ui, egui::include_image!("../../assets/icons/save.svg"), "Save (Ctrl+S)", false, true);
                vsep(ui);
                dsk |= tbtn(ui, egui::include_image!("../../assets/icons/disk.svg"), "Open disk (Ctrl+Shift+D)", false, true);
                img |= tbtn(ui, egui::include_image!("../../assets/icons/image.svg"), "Open disk image (Ctrl+Shift+I)", false, true);
                let ex = self.tabs.get(self.cur).is_some_and(export::can_export);
                xp |= tbtn(ui, egui::include_image!("../../assets/icons/export.svg"), "Export (Ctrl+Shift+E)", false, ex);
                vsep(ui);
                let (cu, cr, has) = self.tabs.get(self.cur).map_or((false, false, false), |t| (!t.undo.is_empty(), !t.redo.is_empty(), true));
                if tbtn(ui, egui::include_image!("../../assets/icons/undo.svg"), "Undo (Ctrl+Z)", false, cu) {
                    if let Some(t) = self.tabs.get_mut(self.cur) {
                        t.undo();
                    }
                }
                if tbtn(ui, egui::include_image!("../../assets/icons/redo.svg"), "Redo (Ctrl+Y)", false, cr) {
                    if let Some(t) = self.tabs.get_mut(self.cur) {
                        t.redo();
                    }
                }
                vsep(ui);
                if tbtn(ui, egui::include_image!("../../assets/icons/copy.svg"), if asc { "Copy text (Ctrl+C)" } else { "Copy hex (Ctrl+C)" }, false, has) {
                    if let Some(t) = self.tabs.get_mut(self.cur) {
                        ctx.copy_text(t.copy());
                    }
                }
                pst |= tbtn(ui, egui::include_image!("../../assets/icons/paste.svg"), if asc { "Paste text (Ctrl+V)" } else { "Paste hex (Ctrl+V)" }, false, has);
                vsep(ui);
                goto |= tbtn(ui, egui::include_image!("../../assets/icons/goto.svg"), "Go to (Ctrl+G)", goto_on, true);
                ff |= tbtn(ui, egui::include_image!("../../assets/icons/find.svg"), "Find (Ctrl+F)", self.find.open, true);
                vsep(ui);
                cmp_open |= tbtn(ui, egui::include_image!("../../assets/icons/compare.svg"), "Compare files (Ctrl+K)", false, true);
                // đủ rộng thì hai ô chọn nằm sát mép phải cùng hàng
                if ui.available_width() >= PICKS_W {
                    self.view_picks(ui);
                } else {
                    wrap = true;
                }
            });
            if wrap {
                ui.horizontal(|ui| self.view_picks(ui));
            }
        });
        if self.about {
            self.about_dialog(ctx, p.dim);
        }
        let mut kill = None;
        let mut ckill: Option<usize> = None;
        if !self.tabs.is_empty() {
            let strip = Frame::new().fill(p.strip).inner_margin(Margin { left: 10, right: 10, top: 6, bottom: 0 });
            egui::TopBottomPanel::top("tabs").show_separator_line(false).frame(strip).show(ctx, |ui| {
                egui::ScrollArea::horizontal().id_salt("tabs").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        for (i, t) in self.tabs.iter().enumerate() {
                            let tip = if t.untitled { t.name.clone() } else { t.path.display().to_string() };
                            let (click, x) = tab(ui, &short(&t.name), i == self.cur && self.cmp_on.is_none(), t.dirty(), i, true, &tip);
                            if x {
                                kill = Some(i);
                            } else if click {
                                self.cur = i;
                                self.cmp_on = None;
                            }
                        }
                        for (k, c) in self.cmps.iter().enumerate() {
                            let label = format!("Compare: {} vs {}", short(&c.na), short(&c.nb));
                            let (click, x) = tab(ui, &label, self.cmp_on == Some(k), false, 1000 + k, true, "");
                            if x {
                                ckill = Some(k);
                            } else if click {
                                self.cmp_on = Some(k);
                            }
                        }
                        ui.add_space(4.0);
                        if tbtn(ui, egui::include_image!("../../assets/icons/plus.svg"), "New tab (Ctrl+N)", false, true) {
                            nw = true;
                        }
                    });
                });
            });
        }
        egui::TopBottomPanel::bottom("status").frame(Frame::new().fill(p.panel).inner_margin(Margin::symmetric(14, 6))).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if self.job.is_some() {
                    if let Some(t) = self.tabs.get(self.cur) {
                        kv(ui, &p, "Offset", format!("{}{}", FMT[self.fmt].2, off(t.sel, self.fmt, 1)));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.job_bar(ui, &p));
                } else if let Some(k) = self.cmp_on.filter(|&k| k < self.cmps.len()) {
                    compare::status(ui, &self.cmps[k], self.fmt, self.cmp_stale(k));
                } else if let Some(t) = self.tabs.get(self.cur) {
                    kv(ui, &p, "Offset", format!("{}{}", FMT[self.fmt].2, off(t.sel, self.fmt, 1)));
                    if t.ss > 0 {
                        vsep(ui);
                        kv(ui, &p, "Sector", format!("{} (+0x{:X})", t.sel / t.ss, t.sel % t.ss));
                    }
                    if let Some(b) = t.byte(t.sel) {
                        for (k, v) in [("Hex", format!("{b:02X}")), ("Dec", b.to_string()), ("Bin", format!("{b:08b}"))] {
                            vsep(ui);
                            kv(ui, &p, k, v);
                        }
                    }
                    let n = t.sel.abs_diff(t.anc) + 1;
                    if n > 1 {
                        vsep(ui);
                        kv(ui, &p, "Selected", format!("{n} bytes"));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(format!("{} bytes", grp(t.len))).monospace().size(12.5).color(p.dim));
                        if !t.rw {
                            ui.label(RichText::new("Read only").size(12.5).color(p.amber));
                        }
                        if t.ss > 0 {
                            ui.label(RichText::new(format!("1 sector = {} bytes", t.ss)).size(12.5).color(p.dim));
                        }
                        if t.dirty() {
                            let (m, d, n) = (t.edit.len() as u64, t.dels.total(), t.ins.values().map(|b| b.len() as u64).sum::<u64>());
                            let txt = [(m, "modified"), (d, "deleted"), (n, "inserted")]
                                .iter()
                                .filter(|x| x.0 > 0)
                                .map(|x| format!("{} {}", x.0, x.1))
                                .collect::<Vec<_>>()
                                .join(" · ");
                            Frame::new().fill(p.amber.gamma_multiply(0.16)).corner_radius(10).inner_margin(Margin::symmetric(9, 1)).show(ui, |ui| {
                                ui.label(RichText::new(txt).size(12.5).color(p.amber));
                            });
                        }
                        if let Some(i) = &t.info {
                            ui.label(RichText::new(i).size(12.5).color(p.dim));
                        }
                        if let Some(e) = t.err.as_ref().or(self.err.as_ref()) {
                            ui.label(RichText::new(e).size(12.5).color(p.red));
                        }
                        if let Some(n) = &t.note {
                            ui.label(RichText::new(n).size(12.5).color(p.red));
                        }
                    });
                } else if let Some(e) = &self.err {
                    ui.label(RichText::new(e).size(12.5).color(p.red));
                }
            });
        });

        if let Some(k) = ckill {
            self.cmps.remove(k);
            self.cmp_on = match self.cmp_on {
                Some(o) if o == k => None,
                Some(o) if o > k => Some(o - 1),
                o => o,
            };
        }
        for c in self.cmps.iter_mut().filter(|c| !c.done) {
            match (self.tabs.get(c.ia), self.tabs.get(c.ib)) {
                (Some(ta), Some(tb)) => c.step(ta, tb),
                _ => c.fail("A file was closed"),
            }
            ctx.request_repaint();
        }
        let cmp_k = self.cmp_on.filter(|&k| k < self.cmps.len());
        if cmp_open && self.cmp_dlg.is_none() {
            self.cmp_dlg = Some(compare::CmpDlg::new(self.cur, self.tabs.len()));
        }
        if self.cmp_dlg.is_some() {
            if let Some(c) = compare::dialog(ctx, &mut self.cmp_dlg, &self.tabs) {
                self.cmps.push(c);
                self.cmp_on = Some(self.cmps.len() - 1);
            }
        }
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
        // Paste Write ghi đè dữ liệu nên bỏ qua khi đang xem Compare
        pw &= cmp_k.is_none()
            && self.closing.is_none()
            && !self.quit_ask
            && self.bpr_dlg.is_none()
            && !self.about
            && self.tabs.get(self.cur).is_some_and(|t| t.goto.is_none() && t.blk.is_none());
        if pst || pw {
            let s = arboard::Clipboard::new().ok().and_then(|mut c| c.get_text().ok());
            if let (Some(s), Some(t)) = (s, self.tabs.get_mut(self.cur)) {
                if pw {
                    t.paste_write(&s);
                } else {
                    t.paste_text(&s);
                }
            }
        }

        if let Some(t) = self.tabs.get_mut(self.cur).filter(|_| cmp_k.is_none()) {
            if mk {
                t.toggle_mark();
            }
            if let Some(up) = mstep {
                t.next_mark(up);
            }
            if !t.marks.is_empty() {
                let fr = Frame::new().fill(p.bg).inner_margin(Margin::symmetric(12, 8));
                egui::TopBottomPanel::bottom("marks").exact_height(140.0).frame(fr).show(ctx, |ui| {
                    ui.strong("Bookmarks");
                    let mut go = None;
                    egui::ScrollArea::vertical().max_height(110.0).auto_shrink([false, true]).show(ui, |ui| {
                        for &(a, b) in &t.marks {
                            let on = t.sel.min(t.anc) == a;
                            if ui.selectable_label(on, format!("0x{a:08X}  –  0x{b:08X}   ({} B)", b - a + 1)).clicked() {
                                go = Some((a, b));
                            }
                        }
                    });
                    if let Some((a, b)) = go {
                        t.goto_mark(a, b);
                    }
                });
            }
        }

        // panel kết quả Find All: mỗi lần tìm là một tab, giữ lại làm lịch sử
        let mut jump: Option<(u64, u64)> = None;
        if cmp_k.is_none() && self.tabs.get(self.cur).is_some_and(|t| !t.finds.is_empty()) {
            let (fmt, cur, enc) = (self.fmt, self.cur, self.enc);
            let fr = Frame::new().fill(p.bg).inner_margin(Margin { left: 12, right: 12, top: 10, bottom: 6 });
            egui::TopBottomPanel::bottom("finds").resizable(true).default_height(200.0).min_height(100.0).frame(fr).show(ctx, |ui| {
                let Some(t) = self.tabs.get_mut(cur) else { return };
                let (mut pick, mut kill) = (None, None);
                egui::ScrollArea::horizontal().id_salt("ftabs").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (i, r) in t.finds.iter().enumerate() {
                            let c = if r.capped { "+" } else if !r.done { "…" } else { "" };
                            let (click, x) = tab(ui, &format!("Find: {} ({}{c})", short(&r.label), r.hits.len()), i == t.fcur, false, 100 + i, false, "");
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
                ui.add_space(4.0);
                let fc = t.fcur.min(t.finds.len() - 1);
                let (n, plen, done) = (t.finds[fc].hits.len(), t.finds[fc].pat.b.len(), t.finds[fc].done);
                let m = plen.min(16);
                let font = FontId::monospace(13.0);
                let cw = ui.fonts(|f| f.glyph_width(&font, '0'));
                let hw = (m * 3 + CTX * 6 + 1) as f32 * cw;
                let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
                for (x, name) in [(14.0, "Offset"), (140.0, "Hex"), (140.0 + hw + 20.0, "Text")] {
                    ui.painter().text(pos2(hr.left() + x, hr.center().y), Align2::LEFT_CENTER, name.to_uppercase(), FontId::proportional(11.5), p.dim);
                }
                ui.painter().hline(hr.x_range(), hr.bottom(), Stroke::new(1.0_f32, p.line));
                if n == 0 && done {
                    ui.label(RichText::new("No matches").color(p.dim));
                }
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, 24.0, n, |ui, range| {
                    for i in range {
                        let o = t.finds[fc].hits[i];
                        let on = t.finds[fc].sel == i;
                        let (rect, r) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                        let pt = ui.painter_at(rect);
                        if on {
                            pt.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), 6.0, p.accent_bg);
                        } else if r.hovered() {
                            pt.rect_filled(rect.shrink2(Vec2::new(0.0, 1.0)), 6.0, p.hover);
                        } else if i % 2 == 1 {
                            pt.rect_filled(rect, 0.0, p.text.gamma_multiply(0.018));
                        }
                        let (hit, ctx_c, txt) = if on { (p.accent_fg, p.accent_fg.gamma_multiply(0.5), p.accent_fg) } else { (p.accent, p.dim, p.text) };
                        let pre = o.min(CTX as u64) as usize; // gần đầu file có thể không đủ 3 byte phía trước
                        let b = t.bytes(o - pre as u64, pre + m + CTX);
                        let mlen = m.min(b.len().saturating_sub(pre));
                        let (bef, mid, aft) = (&b[..pre], &b[pre..pre + mlen], &b[pre + mlen..]);
                        let hexs = |s: &[u8]| s.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ");
                        let mut mid_s = hexs(mid);
                        if plen > m {
                            mid_s.push_str(" …");
                        }
                        let asc = decode(&b, enc);
                        let cy = rect.center().y;
                        let x_mid = rect.left() + 140.0 + CTX as f32 * 3.0 * cw;
                        let x_aft = x_mid + (mid_s.chars().count() + 1) as f32 * cw;
                        pt.text(pos2(rect.left() + 14.0, cy), Align2::LEFT_CENTER, format!("{}{}", FMT[fmt].2, off(o, fmt, 8)), font.clone(), if on { p.accent_fg } else { p.dim });
                        pt.text(pos2(x_mid - pre as f32 * 3.0 * cw, cy), Align2::LEFT_CENTER, hexs(bef), font.clone(), ctx_c);
                        pt.text(pos2(x_mid, cy), Align2::LEFT_CENTER, &mid_s, font.clone(), hit);
                        pt.text(pos2(x_aft, cy), Align2::LEFT_CENTER, hexs(aft), font.clone(), ctx_c);
                        // mỗi ký tự một ô để không lệch cột khi gặp glyph rộng (UTF-8)
                        let tx = rect.left() + 140.0 + hw + 20.0;
                        for (j, &ch) in asc.iter().enumerate() {
                            let in_m = j >= pre && j < pre + mlen;
                            pt.text(pos2(tx + j as f32 * cw, cy), Align2::LEFT_CENTER, ch, font.clone(), if in_m { txt } else { ctx_c });
                        }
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

        // tab so sánh: thanh điều khiển ở trên, danh sách khác biệt ở dưới
        if let Some(k) = cmp_k {
            egui::TopBottomPanel::top("cmpbar").frame(bar(&p, 4)).show(ctx, |ui| compare::bar(ui, &mut self.cmps[k]));
            egui::TopBottomPanel::bottom("cmplist").resizable(true).default_height(170.0).min_height(90.0).frame(Frame::new().fill(p.bg).inner_margin(Margin::symmetric(12, 8))).show(ctx, |ui| {
                let c = &mut self.cmps[k];
                if let (Some(ta), Some(tb)) = (self.tabs.get(c.ia), self.tabs.get(c.ib)) {
                    compare::list(ui, c, ta, tb, self.fmt);
                }
            });
        }

        // hộp thoại Find
        if self.find.open {
            let (mut keep, mut act) = (true, 0);
            // đặt bên trái Data inspector để không che nó
            let wx = ctx.screen_rect().right() - 340.0 - if self.hide_insp || self.tabs.is_empty() { 24.0 } else { 270.0 };
            let f = &mut self.find;
            egui::Window::new("Find")
                .open(&mut keep)
                .collapsible(false)
                .resizable(false)
                .default_pos(pos2(wx, 120.0))
                .show(ctx, |ui| {
                    ui.set_width(310.0);
                    caption(ui, "SEARCH FOR");
                    let hint = if f.hex { "DE AD BE EF" } else { "text" };
                    let r = ui.add(
                        egui::TextEdit::singleline(&mut f.text)
                            .font(TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .hint_text(hint)
                            .margin(Margin::symmetric(10, 8)),
                    );
                    if std::mem::take(&mut f.focus) {
                        r.request_focus();
                    }
                    if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        act = 1;
                        r.request_focus();
                    }
                    ui.add_space(4.0);
                    let lab = |ui: &mut egui::Ui, t: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
                        ui.horizontal(|ui| {
                            ui.allocate_ui_with_layout(Vec2::new(78.0, 28.0), Layout::left_to_right(Align::Center), |ui| ui.label(RichText::new(t).color(p.dim)));
                            add(ui);
                        });
                    };
                    lab(ui, "Type", &mut |ui| {
                        let mut k = if f.hex { 0 } else { 1 };
                        if seg(ui, "ftype", &["Hex", "Text"], &mut k) {
                            f.hex = k == 0;
                        }
                    });
                    lab(ui, "Direction", &mut |ui| {
                        let mut k = if f.up { 0 } else { 1 };
                        if seg(ui, "fdir", &["Up", "Down"], &mut k) {
                            f.up = k == 0;
                        }
                    });
                    ui.horizontal(|ui| {
                        chk(ui, &mut f.case, "Match case", !f.hex);
                        chk(ui, &mut f.wide, "UTF-16 LE", !f.hex);
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if pbtn(ui, "Find Next", true) {
                            act = 1;
                        }
                        if pbtn(ui, "Find All", false) {
                            act = 2;
                        }
                    });
                    if let Some((m, bad)) = &f.msg {
                        ui.label(RichText::new(m).size(12.5).color(if *bad { p.red } else { p.dim }));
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
            self.disk = Some(crate::ui::disk::DiskDlg::new());
        }
        if img {
            self.pick_image();
        }
        self.disk_dialogs(ctx);
        if xp {
            self.open_export();
        }
        if save || sas {
            let i = self.cur;
            if i < self.tabs.len() {
                if sas {
                    self.save_as(i);
                } else {
                    self.save_tab(i);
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
                t.blk = Some(Blk::new(lo, t.sel.max(t.anc)));
            }
            if let Some(mut b) = t.blk.take() {
                let mx = t.maxsel();
                let (keep, ok) = select_block::show(ctx, &mut b, mx);
                let done = ok && b.range(mx).map(|(s, e)| (t.anc, t.sel, t.nib, t.top) = (s, e, None, (s / t.bpr.max(1)).saturating_sub(1))).is_ok();
                if !done && keep && !ctx.input(|i| i.key_pressed(Key::Escape)) {
                    t.blk = Some(b);
                }
            }
            if goto {
                t.goto = Some(String::new());
            }
            if let Some(mut s) = t.goto.take() {
                let (mut keep, mut go, err) = (true, false, t.goto_err);
                egui::Window::new("Go to").open(&mut keep).collapsible(false).resizable(false).anchor(Align2::CENTER_TOP, Vec2::new(0.0, 140.0)).show(ctx, |ui| {
                    ui.label(RichText::new(format!("{fl}  ·  0x…  0o…  +N  -N")).size(12.5).color(p.dim));
                    let r = ui.add(egui::TextEdit::singleline(&mut s).font(TextStyle::Monospace).hint_text("0x1F4A, 0o17, +16, -4").margin(Margin::symmetric(10, 8)));
                    r.request_focus();
                    go = (r.lost_focus() || r.has_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
                    if err {
                        ui.label(RichText::new("Invalid offset").size(12.5).color(p.red));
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
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                for (k, t, pr) in [(1, "Save", true), (2, "Don't save", false), (0, "Cancel", false)] {
                                    if pbtn(ui, t, pr) {
                                        act = Some(k);
                                    }
                                }
                            });
                        });
                    match act {
                        Some(1) => {
                            if self.save_tab(i) {
                                self.close(i);
                                self.closing = None;
                            } else if self.job.is_some() {
                                (self.after, self.closing) = (Some(After::Close), None);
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
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        for (k, t, pr) in [(1, "Save all", true), (2, "Don't save", false), (0, "Cancel", false)] {
                            if pbtn(ui, t, pr) {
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
                    } else if self.job.is_some() {
                        self.after = Some(After::Quit);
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
        if !self.hide_insp && !self.tabs.is_empty() && cmp_k.is_none() {
            let d = self.tabs.get(self.cur).map(|t| t.bytes(t.sel, 8)).unwrap_or_default();
            let be = &mut self.be;
            let (ent, cur, tabs) = (!self.hide_ent, self.cur, &mut self.tabs);
            let fr = Frame::new().fill(p.panel).inner_margin(Margin::same(12));
            egui::SidePanel::right("insp").resizable(false).exact_width(252.0).frame(fr).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    caption(ui, "DATA INSPECTOR");
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut k = *be as usize; // 0 = Little, 1 = Big
                        if seg(ui, "endian", &["Little", "Big"], &mut k) {
                            *be = k == 1;
                        }
                    });
                });
                ui.add_space(6.0);
                Frame::new().fill(p.bg).stroke(Stroke::new(1.0_f32, p.line)).corner_radius(10).inner_margin(Margin::same(4)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let w = ui.available_width();
                    for (i, (k, v)) in inspect(&d, *be).into_iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 26.0), Sense::click());
                        let resp = resp.on_hover_text("Click to copy");
                        let pt = ui.painter();
                        let h = resp.hovered();
                        if h {
                            pt.rect_filled(r, 6.0, p.accent_bg);
                        } else if i % 2 == 1 {
                            pt.rect_filled(r, 6.0, p.text.gamma_multiply(0.03));
                        }
                        pt.text(pos2(r.left() + 10.0, r.center().y), Align2::LEFT_CENTER, k, FontId::proportional(13.0), if h { p.accent_fg } else { p.dim });
                        let vc = if v == "—" { p.faint } else if h { p.accent_fg } else { p.text };
                        let shown = match k {
                            "Float32" => compact_float(&v, 5),
                            "Float64" => compact_float(&v, 8),
                            _ => v.clone(),
                        };
                        pt.text(pos2(r.right() - 10.0, r.center().y), Align2::RIGHT_CENTER, &shown, FontId::monospace(13.0), vc);
                        if resp.clicked() && v != "—" {
                            ui.ctx().copy_text(v);
                        }
                    }
                });
                if let (true, Some(t)) = (ent, tabs.get_mut(cur)) {
                    ui.add_space(14.0);
                    t.regions_ui(ui);
                }
            });
        }
        if let Some(mut s) = self.bpr_dlg.take() {
            let (mut keep, mut ok, mut cancel) = (true, false, false);
            let n = s.trim().parse::<usize>().ok().filter(|n| (1..=64).contains(n));
            egui::Window::new("Bytes per row").open(&mut keep).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.label(RichText::new("1 – 64").size(12.5).color(p.dim));
                let r = ui.add(egui::TextEdit::singleline(&mut s).font(TextStyle::Monospace).margin(Margin::symmetric(10, 8)));
                ok = (r.lost_focus() || r.has_focus()) && ui.input(|i| i.key_pressed(Key::Enter));
                r.request_focus();
                if n.is_none() {
                    ui.label(RichText::new("Enter a number from 1 to 64").size(12.5).color(p.red));
                }
                ui.horizontal(|ui| {
                    ok |= pbtn(ui, "OK", true);
                    cancel = pbtn(ui, "Cancel", false);
                });
            });
            match n {
                Some(n) if ok => self.bpr = n,
                _ if keep && !cancel && !ctx.input(|i| i.key_pressed(Key::Escape)) => self.bpr_dlg = Some(s),
                _ => {}
            }
        }
        let lock = self.closing.is_some() || self.quit_ask || self.bpr_dlg.is_some() || self.about;
        if !self.hide_ent && cmp_k.is_none() {
            if let Some(t) = self.tabs.get_mut(self.cur) {
                // thêm sau Data inspector nên nằm giữa lưới hex và inspector: Graph sát lưới, Slim sát inspector
                for (id, graph, w) in [("ent_slim", false, 20.0), ("ent_graph", true, 64.0)] {
                    egui::SidePanel::right(id)
                        .resizable(false)
                        .exact_width(w)
                        .frame(Frame::new().fill(p.bg))
                        .show(ctx, |ui| t.entropy_bar(ui, graph, lock));
                }
            }
        }
        egui::CentralPanel::default().frame(Frame::new().fill(p.bg)).show(ctx, |ui| {
            if let Some(k) = cmp_k {
                let c = &mut self.cmps[k];
                if let (Some(ta), Some(tb)) = (self.tabs.get(c.ia), self.tabs.get(c.ib)) {
                    compare::view(ui, c, ta, tb, self.fmt, self.enc);
                }
                return;
            }
            match self.tabs.get_mut(self.cur) {
                Some(t) => {
                    (t.fmt, t.enc) = (self.fmt, self.enc);
                    t.grid(ui, lock, self.bpr as u64, self.cols);
                    (self.fmt, self.enc) = (t.fmt, t.enc);
                }
                None => self.empty_screen(ui),
            }
        });

        self.export_dialog(ctx);

        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let (r, c) = (ctx.screen_rect(), p.accent);
            let pt = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("drop")));
            pt.rect_filled(r, 0.0, c.gamma_multiply(0.16));
            let b = Rect::from_center_size(r.center(), Vec2::new(380.0, 160.0));
            pt.rect_filled(b, 16.0, p.raised);
            let pts = [b.left_top(), b.right_top(), b.right_bottom(), b.left_bottom(), b.left_top()];
            pt.extend(egui::Shape::dashed_line(&pts, Stroke::new(2.0_f32, c), 8.0, 6.0));
            pt.text(b.center() - Vec2::new(0.0, 12.0), Align2::CENTER_CENTER, "Drop files to open", FontId::proportional(18.0), c);
            pt.text(b.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Each file opens in its own tab", FontId::proportional(13.0), p.dim);
        }
    }
}
