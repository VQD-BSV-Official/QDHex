// danh sách Recent: dùng cho menu File và màn hình khi chưa mở file nào
use std::f32::consts::{FRAC_PI_2, PI};
use eframe::egui::{self, pos2, Align2, Color32, FontId, Mesh, Pos2, Rect, Sense, Shape, Stroke, Vec2};
use crate::app::App;
use super::widgets::{mi, msep, pal};

enum Act {
    Open(usize),
    Pin(usize),
    Remove(usize),
}

// vẽ bằng painter để không phụ thuộc font có glyph ★ ☆ hay không
fn star(pt: &egui::Painter, c: Pos2, r: f32, col: Color32, fill: bool) {
    let v: Vec<Pos2> = (0..10)
        .map(|i| {
            let (a, r) = (i as f32 * PI / 5.0 - FRAC_PI_2, if i % 2 == 0 { r } else { r * 0.45 });
            c + Vec2::new(a.cos(), a.sin()) * r
        })
        .collect();
    if fill {
        let mut m = Mesh::default();
        m.colored_vertex(c, col);
        for &p in &v {
            m.colored_vertex(p, col);
        }
        for i in 0..10 {
            m.add_triangle(0, i + 1, (i + 1) % 10 + 1);
        }
        pt.add(Shape::mesh(m));
    }
    pt.add(Shape::closed_line(v, Stroke::new(1.3_f32, col)));
}

impl App {
    pub(crate) fn recent_list(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        if self.recent.0.is_empty() {
            ui.label(egui::RichText::new("No recent files").color(p.dim));
            return;
        }
        let mut order: Vec<usize> = (0..self.recent.0.len()).collect();
        order.sort_by_key(|&i| !self.recent.0[i].pin); // ghim lên đầu, còn lại giữ thứ tự
        let mut act = None;
        for i in order {
            let it = &self.recent.0[i];
            let (row, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), Sense::hover());
            let sr = Rect::from_min_size(row.min, Vec2::new(30.0, row.height()));
            let xr = Rect::from_min_size(pos2(row.right() - 28.0, row.top()), Vec2::new(28.0, row.height()));
            let fr = Rect::from_min_max(pos2(sr.right(), row.top()), pos2(xr.left(), row.bottom()));
            let id = ui.id().with(("recent", &it.path));
            let s = ui.interact(sr, id.with(0), Sense::click()).on_hover_text(if it.pin { "Unpin" } else { "Pin" });
            let full = it.path.display().to_string();
            let full = full.strip_prefix(r"\\?\").unwrap_or(&full);
            let f = ui.interact(fr, id.with(1), Sense::click()).on_hover_text(full);
            let x = ui.interact(xr, id.with(2), Sense::click()).on_hover_text("Remove from list (file is not deleted)");
            let pt = ui.painter_at(row);
            for r in [&s, &f, &x] {
                if r.hovered() {
                    pt.rect_filled(r.rect, 6.0, p.accent_bg);
                }
            }
            star(&pt, sr.center(), 9.0, if it.pin { p.amber } else { p.dim }, it.pin);
            let found = it.path.is_file();
            let name = it.path.file_name().map_or_else(|| full.to_string(), |n| n.to_string_lossy().into_owned());
            let dir = it.path.parent().map(|d| d.display().to_string()).unwrap_or_default();
            let dir = dir.strip_prefix(r"\\?\").unwrap_or(&dir);
            let clip = ui.painter_at(fr);
            let col = if found { p.text } else { p.dim };
            let nr = clip.text(pos2(fr.left() + 6.0, fr.center().y), Align2::LEFT_CENTER, name, FontId::proportional(14.0), col);
            if !found {
                clip.hline(nr.x_range(), nr.center().y, Stroke::new(1.0_f32, p.dim));
            }
            clip.text(pos2(nr.right() + 10.0, fr.center().y), Align2::LEFT_CENTER, dir, FontId::proportional(12.5), p.dim);
            egui::Image::new(egui::include_image!("../../assets/icons/close.svg"))
                .tint(p.dim)
                .paint_at(ui, Rect::from_center_size(xr.center(), Vec2::splat(11.0)));
            if s.clicked() {
                act = Some(Act::Pin(i));
            }
            if f.clicked() {
                act = Some(Act::Open(i));
            }
            if x.clicked() {
                act = Some(Act::Remove(i));
            }
        }
        msep(ui);
        if mi(ui, None, "Clear recent", "") {
            self.recent.0.retain(|i| i.pin);
        }
        match act {
            Some(Act::Open(i)) => {
                let path = self.recent.0[i].path.clone();
                if path.is_file() {
                    self.add(path);
                } else {
                    self.err = Some(format!("File not found: {}", path.display()));
                }
                ui.close_menu();
            }
            Some(Act::Pin(i)) => self.recent.0[i].pin ^= true,
            Some(Act::Remove(i)) => {
                self.recent.0.remove(i);
            }
            None => {}
        }
    }

    pub(crate) fn empty_screen(&mut self, ui: &mut egui::Ui) {
        let p = pal(ui);
        let w = ui.available_width().min(520.0);
        ui.add_space(48.0);
        ui.vertical_centered(|ui| ui.label(egui::RichText::new("Ctrl+N new file  ·  Ctrl+O open  ·  or drop files here").color(p.dim)));
        if let Some(e) = &self.err {
            ui.vertical_centered(|ui| ui.colored_label(p.red, e));
        }
        if self.recent.0.is_empty() {
            return;
        }
        ui.add_space(24.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - w) / 2.0);
                ui.vertical(|ui| {
                    ui.set_width(w);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    self.recent_list(ui);
                });
            });
        });
    }
}
