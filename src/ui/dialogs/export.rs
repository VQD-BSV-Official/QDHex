// hộp thoại Export; tiến trình ghi trên thanh trạng thái
use std::path::{Component, Path, PathBuf, Prefix};
use eframe::egui::{self, Id, Key, Rect, RichText, Sense, Vec2, ViewportCommand};
use crate::{app::{After, App}, model::{disk, Job, JobKind, Tab}};
use crate::ui::widgets::{Pal, pbtn};

pub(crate) struct ExpDlg {
    src: PathBuf, // Tab::path, không giữ chỉ số vì tab có thể bị đóng
    sel: (u64, u64), // [đầu, cuối)
    whole: bool,
    hex: bool,
    fill: bool,
    path: String,
    confirm: bool, // đã cảnh báo ghi đè
    err: Option<String>,
}

pub(crate) fn can_export(t: &Tab) -> bool {
    !t.untitled && (t.dev || t.ss > 0) && t.len > 0
}

fn size(n: u64) -> String {
    let (mut v, mut u) = (n as f64, 0);
    while v >= 1024.0 && u < 4 {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 { format!("{n} B") } else { format!("{v:.2} {}", ["", "KiB", "MiB", "GiB", "TiB"][u]) }
}

// "\\.\PhysicalDrive1@1048576" -> 1
fn drive_of(t: &Tab) -> Option<u32> {
    let s = t.path.to_str()?.rsplit_once("PhysicalDrive")?.1;
    s.split('@').next()?.parse().ok()
}

// lý do không được ghi vào đường dẫn này
fn refuse(t: &Tab, p: &Path) -> Option<&'static str> {
    if !p.is_absolute() {
        return Some("Enter a full output path");
    }
    if p.is_dir() {
        return Some("Output path is a folder");
    }
    if std::fs::canonicalize(p).is_ok_and(|c| c == t.path) {
        return Some("Output must differ from the source");
    }
    if let (true, Some(n), Some(dir)) = (t.dev, drive_of(t), p.parent()) {
        let dir = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        if let Some(Component::Prefix(x)) = dir.components().next() {
            if let Prefix::Disk(c) | Prefix::VerbatimDisk(c) = x.kind() {
                if disk::letter_within(c.to_ascii_uppercase() as char, n, t.base, t.plen) {
                    return Some("Output is on the device being read");
                }
            }
        }
    }
    None
}

impl App {
    pub(crate) fn open_export(&mut self) {
        let Some(t) = self.tabs.get(self.cur).filter(|t| can_export(t)) else { return };
        let (lo, hi) = (t.sel.min(t.anc), t.sel.max(t.anc).min(t.len - 1));
        self.exp = Some(ExpDlg {
            src: t.path.clone(),
            sel: (lo.min(hi), hi + 1),
            whole: lo == hi,
            hex: false,
            fill: true,
            path: String::new(),
            confirm: false,
            err: None,
        });
    }

    pub(crate) fn export_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.exp.take() else { return };
        let Some(t) = self.tabs.iter().find(|t| t.path == d.src) else { return };
        let what = match () {
            _ if !t.dev => "image",
            _ if t.base > 0 => "partition",
            _ => "drive",
        };
        let (mut go, mut keep) = (false, true);
        let m = egui::Modal::new(Id::new("export")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.strong(format!("Export · {}", t.name));
            ui.add_space(8.0);
            egui::Grid::new("g").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
                ui.label("Range");
                ui.horizontal(|ui| {
                    let whole = format!("Whole {what} ({})", size(t.len));
                    let sel = format!("Selection ({})", size(d.sel.1 - d.sel.0));
                    egui::ComboBox::from_id_salt("r").width(230.0).selected_text(if d.whole { &whole } else { &sel }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.whole, false, &sel);
                        ui.selectable_value(&mut d.whole, true, &whole);
                    });
                    let old = d.hex;
                    egui::ComboBox::from_id_salt("f").selected_text(if d.hex { ".txt (hex)" } else { ".bin" }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.hex, false, ".bin");
                        ui.selectable_value(&mut d.hex, true, ".txt (hex)");
                    });
                    if old != d.hex && !d.path.is_empty() {
                        d.path = Path::new(&d.path).with_extension(if d.hex { "txt" } else { "bin" }).display().to_string();
                        d.confirm = false;
                    }
                });
                ui.end_row();
                ui.label("Path");
                ui.horizontal(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut d.path).desired_width(290.0)).changed() {
                        (d.confirm, d.err) = (false, None);
                    }
                    if ui.button("Browse…").clicked() {
                        let ext = if d.hex { "txt" } else { "bin" };
                        let name: String = t.name.chars().filter(|c| c.is_alphanumeric()).collect();
                        if let Some(p) = rfd::FileDialog::new().set_file_name(format!("{name}.{ext}")).save_file() {
                            // hộp thoại hệ thống đã hỏi ghi đè
                            (d.path, d.confirm, d.err) = (p.display().to_string(), true, None);
                        }
                    }
                });
                ui.end_row();
            });
            ui.checkbox(&mut d.fill, "Fill bad sectors with 00");
            let n = if d.whole { t.len } else { d.sel.1 - d.sel.0 };
            ui.weak(format!("Output ≈ {}", size(if d.hex { n.saturating_mul(3) } else { n })));
            if let Some(e) = &d.err {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                go = pbtn(ui, "Export", true);
                keep = !pbtn(ui, "Cancel", false);
            });
        });
        if !keep || m.should_close() {
            return;
        }
        if go {
            let p = PathBuf::from(d.path.trim());
            if let Some(e) = refuse(t, &p) {
                d.err = Some(e.into());
            } else if p.exists() && !d.confirm {
                (d.confirm, d.err) = (true, Some("File exists. Press Export again to overwrite".into()));
            } else {
                let (a, z) = if d.whole { (0, t.len) } else { d.sel };
                match Job::new(t, JobKind::Export, p, a, z, d.hex, d.fill) {
                    Ok(j) => return self.job = Some(j),
                    Err(e) => d.err = Some(e.to_string()),
                }
            }
        }
        self.exp = Some(d);
    }

    // khi đang ghi: chỉ cho bấm chuột vào nút huỷ (cuộn vẫn được), bỏ phím và file thả vào
    pub(crate) fn job_filter(&mut self, raw: &mut egui::RawInput) {
        if self.job.is_none() {
            return;
        }
        raw.events.retain(|e| match e {
            egui::Event::Key { key: Key::Escape, pressed: true, .. } => {
                self.job_stop = true;
                false
            }
            egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) | egui::Event::Touch { .. } => false,
            egui::Event::PointerButton { pos, pressed: true, .. } => self.job_x.is_some_and(|r| r.contains(*pos)),
            _ => true,
        });
        raw.dropped_files.clear();
    }

    // gọi đầu mỗi khung hình: ghi thêm một lát
    pub(crate) fn job_step(&mut self, ctx: &egui::Context) {
        let stop = std::mem::take(&mut self.job_stop);
        let Some(mut j) = self.job.take() else { return };
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
        let Some(i) = self.tabs.iter().position(|t| t.path == j.src) else { return };
        // huỷ: Drop của Job xoá file tạm
        if stop {
            return self.after = None;
        }
        match j.step(&self.tabs[i]) {
            Ok(false) => self.job = Some(j),
            Ok(true) => self.finish_job(ctx, i, j),
            Err(e) => {
                self.after = None;
                self.err = Some(format!("{}: {e}", j.dest.display()));
            }
        }
        ctx.request_repaint();
    }

    // phần tiến trình trên thanh trạng thái, xếp từ phải sang trái
    pub(crate) fn job_bar(&mut self, ui: &mut egui::Ui, p: &Pal) {
        let Some(j) = &self.job else { return };
        let (done, total, speed) = j.progress();
        let r = done as f32 / total.max(1) as f32;
        let text = |s: String, c| RichText::new(s).size(12.5).color(c);
        let x = ui.add(egui::Button::new(text("✖".into(), p.text)).frame(false)).on_hover_text("Cancel (Esc)");
        self.job_x = Some(x.rect);
        self.job_stop |= x.clicked();
        ui.label(text(format!("{:.0}%", (r * 100.0).floor()), p.text).monospace());
        let (bar, _) = ui.allocate_exact_size(Vec2::new(160.0, 4.0), Sense::hover());
        ui.painter().rect_filled(bar, 2.0, p.line);
        ui.painter().rect_filled(Rect::from_min_size(bar.min, Vec2::new(bar.width() * r, bar.height())), 2.0, p.accent);
        let left = ((total - done) as f64 / speed.max(1.0)).ceil();
        ui.label(text(format!("{} / {} · {left} s left", size(done), size(total)), p.dim));
        let verb = if j.kind == JobKind::Export { "Exporting" } else { "Saving" };
        ui.label(text(format!("{verb} {}", j.dest.file_name().unwrap_or_default().to_string_lossy()), p.text));
        ui.ctx().request_repaint();
    }

    fn finish_job(&mut self, ctx: &egui::Context, i: usize, j: Job) {
        let r = match j.kind {
            JobKind::Save => self.tabs[i].commit_save(&j.tmp),
            _ => std::fs::rename(&j.tmp, &j.dest).map_err(|e| format!("{}: {e}", j.dest.display())),
        };
        let r = r.and_then(|()| if j.kind == JobKind::SaveAs { self.reopen_as(i, j.dest.clone()) } else { Ok(()) });
        if let Err(e) = r {
            self.after = None;
            return self.err = Some(e);
        }
        self.err = None;
        if j.kind == JobKind::Export {
            self.tabs[i].info = Some(match j.bad {
                0 => format!("Exported to {}", j.dest.display()),
                n => format!("Exported · {n} bad sector(s) filled with 00, first at 0x{:X}", j.first_bad),
            });
        }
        match self.after.take() {
            Some(After::Close) => self.close(i),
            Some(After::Quit) => {
                if self.save_all() {
                    self.force = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                } else if self.job.is_some() {
                    self.after = Some(After::Quit);
                }
            }
            None => {}
        }
        ctx.request_repaint();
    }
}
