use std::{fs::File, path::PathBuf};

use eframe::egui::{self, pos2, Align2, Color32, FontId, Key, RichText, Sense, Vec2};

use crate::{app::App, model::{disk::{self, Drive}, Tab}, util::pnum};

const SS: [u64; 4] = [512, 1024, 2048, 4096];

// thứ sẽ mở: cả ổ, một phân vùng (base/len trong ổ) hoặc file image
pub(crate) struct Source {
    path: PathBuf, // khóa chống mở trùng tab
    name: String,
    desc: String,
    base: u64,
    len: u64,
    al: u64, // sector size tự nhận, cũng là độ căn khi đọc thô
    drive: Option<u32>,
}

pub(crate) struct DiskDlg {
    drives: Vec<Drive>,
    rows: Vec<(usize, Option<usize>)>, // (ổ, phân vùng)
    sel: usize,
}

pub(crate) struct SecDlg {
    src: Source,
    opt: usize, // 0..4 theo SS, 4 = Custom
    custom: String,
}

fn grp(n: u64) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(c);
    }
    o
}

fn size(n: u64) -> String {
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1024.0 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{n} B") } else { format!("{v:.1} {}", ["", "KiB", "MiB", "GiB", "TiB"][u]) }
}

impl DiskDlg {
    pub(crate) fn new() -> Self {
        let drives = disk::drives();
        let mut rows = vec![];
        for (i, d) in drives.iter().enumerate() {
            rows.push((i, None));
            rows.extend((0..d.parts.len()).map(|j| (i, Some(j))));
        }
        DiskDlg { drives, rows, sel: 0 }
    }

    fn source(&self) -> Option<Source> {
        let &(i, p) = self.rows.get(self.sel)?;
        let d = &self.drives[i];
        let dn = format!("PhysicalDrive{}", d.n);
        Some(match p {
            None => Source { path: PathBuf::from(format!(r"\\.\{dn}")), desc: format!("Whole drive · {}", d.style), name: dn, base: 0, len: d.len, al: d.al, drive: Some(d.n) },
            Some(j) => {
                let q = &d.parts[j];
                let l = q.letter.map_or(String::new(), |c| format!(" ({c}:)"));
                Source {
                    path: PathBuf::from(format!(r"\\.\{dn}@{}", q.off)),
                    desc: format!("Partition · {}", q.kind),
                    name: format!("{dn} #{}{l}", q.num),
                    base: q.off,
                    len: q.len,
                    al: d.al,
                    drive: Some(d.n),
                }
            }
        })
    }
}

impl SecDlg {
    fn new(src: Source) -> Self {
        SecDlg { opt: SS.iter().position(|&v| v == src.al).unwrap_or(4), custom: src.al.to_string(), src }
    }
}

impl App {
    pub(crate) fn pick_image(&mut self) {
        let Some(p) = rfd::FileDialog::new().set_title("Open disk image").pick_file() else { return };
        match File::open(&p).and_then(|f| Ok((f.metadata()?.len(), disk::guess_ss(&f)))) {
            Ok((0, _)) => self.err = Some(format!("{}: empty file", p.display())),
            Ok((len, al)) => {
                self.err = None;
                let dir = p.parent().map_or(String::new(), |d| d.display().to_string());
                let name = p.file_name().map_or(String::new(), |s| s.to_string_lossy().into_owned());
                let path = std::fs::canonicalize(&p).unwrap_or(p);
                self.sec = Some(SecDlg::new(Source { path, name, desc: format!("Disk image · {dir}"), base: 0, len, al, drive: None }));
            }
            Err(e) => self.err = Some(format!("{}: {e}", p.display())),
        }
    }

    fn open_src(&mut self, s: &Source, ss: u64) {
        if let Some(i) = self.tabs.iter().position(|t| t.path == s.path) {
            self.tabs[i].ss = ss;
            self.cur = i;
            self.cmp_on = None;
            return;
        }
        let f = match s.drive {
            Some(n) => disk::open_dev(&format!(r"\\.\PhysicalDrive{n}")),
            None => File::open(&s.path),
        };
        match f {
            Ok(f) => {
                let mut t = Tab {
                    f: Some(f),
                    name: s.name.clone(),
                    path: s.path.clone(),
                    len: s.len,
                    plen: s.len,
                    base: s.base,
                    al: s.al,
                    ss,
                    dev: s.drive.is_some(),
                    ..Default::default()
                };
                (t.fmt, t.enc) = (self.fmt, self.enc);
                t.relay();
                self.err = None;
                self.tabs.push(t);
                self.cur = self.tabs.len() - 1;
                self.cmp_on = None;
            }
            Err(e) => self.err = Some(format!("{}: {e}", s.name)),
        }
    }

    pub(crate) fn disk_dialogs(&mut self, ctx: &egui::Context) {
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        if let Some(mut d) = self.disk.take() {
            let (mut keep, mut act) = (true, 0);
            egui::Window::new("Open disk / partition").open(&mut keep).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.set_width(480.0);
                if d.rows.is_empty() {
                    ui.colored_label(Color32::ORANGE, "No drives found. Run QDHex as Administrator to read physical drives.");
                }
                egui::ScrollArea::vertical().max_height(280.0).show(ui, |ui| {
                    for k in 0..d.rows.len() {
                        let (i, p) = d.rows[k];
                        let dr = &d.drives[i];
                        let (name, kind, sz) = match p {
                            None => (format!("PhysicalDrive{}", dr.n), dr.style.to_string(), dr.len),
                            Some(j) => {
                                let q = &dr.parts[j];
                                (format!("#{}{}", q.num, q.letter.map_or(String::new(), |c| format!(" ({c}:)"))), q.kind.clone(), q.len)
                            }
                        };
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
                        let v = ui.visuals();
                        let sel = k == d.sel;
                        let fill = if sel {
                            v.selection.bg_fill
                        } else if resp.hovered() {
                            v.widgets.hovered.weak_bg_fill
                        } else if k & 1 == 1 {
                            v.text_color().gamma_multiply(0.04)
                        } else {
                            Color32::TRANSPARENT
                        };
                        let (fg, dim) = if sel { (v.selection.stroke.color, v.selection.stroke.color) } else { (v.text_color(), v.weak_text_color()) };
                        let (pt, y) = (ui.painter(), r.center().y);
                        pt.rect_filled(r, 3.0, fill);
                        pt.text(pos2(r.left() + 8.0 + if p.is_some() { 20.0 } else { 0.0 }, y), Align2::LEFT_CENTER, name, FontId::proportional(14.0), fg);
                        pt.text(pos2(r.left() + 230.0, y), Align2::LEFT_CENTER, kind, FontId::proportional(13.0), dim);
                        pt.text(pos2(r.right() - 8.0, y), Align2::RIGHT_CENTER, size(sz), FontId::monospace(13.0), dim);
                        if resp.clicked() {
                            d.sel = k;
                        }
                        if resp.double_clicked() {
                            act = 1;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if ui.add_enabled(!d.rows.is_empty(), egui::Button::new("Open")).clicked() {
                        act = 1;
                    }
                    if ui.button("Cancel").clicked() {
                        act = 2;
                    }
                });
            });
            keep &= act != 2 && !esc;
            if act == 1 {
                if let Some(s) = d.source() {
                    self.sec = Some(SecDlg::new(s));
                    keep = false;
                }
            }
            if keep {
                self.disk = Some(d);
            }
        }
        if let Some(mut s) = self.sec.take() {
            let (mut keep, mut act, len) = (true, 0, s.src.len);
            let cus = pnum(&s.custom).filter(|v| v % 16 == 0 && (16..=1 << 24).contains(v)); // hàng hex 16 byte nên sector phải chia hết cho 16
            let ss = if s.opt < 4 { Some(SS[s.opt]) } else { cus };
            egui::Window::new("Sector size").open(&mut keep).collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(RichText::new(&s.src.name).strong());
                ui.weak(format!("{} · {}", s.src.desc, size(len)));
                ui.separator();
                ui.weak(format!("Bytes per sector · auto: {}", s.src.al));
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let w = ui.available_width();
                    for k in 0..5 {
                        let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::click());
                        let (on, v) = (s.opt == k, ui.visuals());
                        let (fg, dim) = if on { (v.selection.stroke.color, v.selection.stroke.color) } else { (v.text_color(), v.weak_text_color()) };
                        let bg = if on { Some(v.selection.bg_fill) } else { resp.hovered().then_some(v.widgets.hovered.weak_bg_fill) };
                        let (pt, y, c) = (ui.painter().clone(), r.center().y, pos2(r.left() + 14.0, r.center().y));
                        if let Some(bg) = bg {
                            pt.rect_filled(r, 4.0, bg);
                        }
                        pt.circle_stroke(c, 7.0, egui::Stroke::new(1.5_f32, fg));
                        if on {
                            pt.circle_filled(c, 3.5, fg);
                        }
                        if k < 4 {
                            pt.text(pos2(r.left() + 30.0, y), Align2::LEFT_CENTER, format!("{} bytes", SS[k]), FontId::proportional(14.0), fg);
                            pt.text(pos2(r.right() - 8.0, y), Align2::RIGHT_CENTER, format!("{} sectors", grp(len.div_ceil(SS[k]))), FontId::monospace(13.0), dim);
                        } else {
                            pt.text(pos2(r.left() + 30.0, y), Align2::LEFT_CENTER, "Custom", FontId::proportional(14.0), fg);
                            let er = egui::Rect::from_min_size(pos2(r.left() + 92.0, y - 11.0), Vec2::new(90.0, 22.0));
                            let te = ui.put(er, egui::TextEdit::singleline(&mut s.custom).font(egui::TextStyle::Monospace));
                            if te.changed() || te.gained_focus() {
                                s.opt = 4;
                            }
                            if te.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                                act = 1;
                            }
                        }
                        if resp.clicked() {
                            s.opt = k;
                        }
                    }
                });
                ui.separator();
                match ss {
                    Some(v) => {
                        ui.label(RichText::new(format!("1 sector = {v} bytes")).size(15.0).strong());
                        ui.weak(format!("{} sectors · {} bytes", grp(len.div_ceil(v)), grp(len)));
                    }
                    None => {
                        ui.colored_label(Color32::LIGHT_RED, "Custom size must be a multiple of 16 (16 – 16777216)");
                    }
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(ss.is_some(), egui::Button::new("Open")).clicked() {
                        act = 1;
                    }
                    if ui.button("Cancel").clicked() {
                        act = 2;
                    }
                });
            });
            keep &= act != 2 && !esc;
            if let (1, Some(v)) = (act, ss) {
                self.open_src(&s.src, v);
                keep = false;
            }
            if keep {
                self.sec = Some(s);
            }
        }
    }
}
