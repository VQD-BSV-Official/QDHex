// thanh entropy cạnh lưới hex: Slim (dải màu) hoặc Graph (đường cong)
use std::time::{Duration, Instant};
use eframe::egui::{self, pos2, Color32, Mesh, Rect, Sense, Shape, Stroke, StrokeKind, Vec2};
use crate::model::Tab;
use crate::util::{FMT, off};
use super::widgets::{Pal, pal};

pub(crate) const ENT: [&str; 3] = ["Off", "Slim", "Graph"];
const MAXN: u64 = 1024; // số khối tối đa trên thanh
const MINB: u64 = 512; // khối nhỏ nhất
const SAMPLE: u64 = 4096; // mỗi khối chỉ đọc tối đa từng này byte, để file/ổ lớn vẫn nhanh

#[derive(Default)]
pub(crate) struct Entropy {
    vals: Vec<f32>, // < 0 = chưa tính
    next: usize,
    key: (u64, usize, usize), // (len, undo, redo): đổi thì tính lại
}

// entropy Shannon, 0..8 bit mỗi byte
fn shannon(d: &[u8]) -> f32 {
    let mut n = [0u32; 256];
    for &b in d {
        n[b as usize] += 1;
    }
    let t = d.len() as f32;
    n.iter().filter(|&&c| c > 0).map(|&c| c as f32 / t).map(|p| -p * p.log2()).sum()
}

fn kind(e: f32) -> &'static str {
    match () {
        _ if e < 1.0 => "Mostly one value",
        _ if e < 6.0 => "Text or header",
        _ if e < 7.2 => "Dense data",
        _ => "Compressed or encrypted",
    }
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn heat(p: &Pal, e: f32) -> Color32 {
    match () {
        _ if e < 0.0 => p.line,
        _ if e < 4.0 => mix(p.line, p.high, e / 4.0),
        _ if e < 6.5 => mix(p.high, p.accent, (e - 4.0) / 2.5),
        _ => mix(p.accent, p.amber, (e - 6.5) / 1.5),
    }
}

impl Tab {
    // tính dần, mỗi khung hình tối đa vài ms để giao diện không bị đơ
    fn ent_step(&mut self, ctx: &egui::Context) -> u64 {
        let bs = self.len.div_ceil(MAXN).max(MINB);
        let n = self.len.div_ceil(bs) as usize;
        let key = (self.len, self.undo.len(), self.redo.len());
        if self.ent.key != key {
            // giữ giá trị cũ trong lúc tính lại để thanh không chớp
            self.ent.vals.resize(n, -1.0);
            self.ent.next = 0;
            self.ent.key = key;
        }
        let t0 = Instant::now();
        while self.ent.next < n && t0.elapsed() < Duration::from_millis(4) {
            let at = self.ent.next as u64 * bs;
            let d = self.chunk(at, bs.min(SAMPLE).min(self.len - at) as usize);
            self.ent.vals[self.ent.next] = shannon(&d);
            self.ent.next += 1;
        }
        if self.ent.next < n {
            ctx.request_repaint();
        }
        bs
    }

    pub(crate) fn entropy_bar(&mut self, ui: &mut egui::Ui, graph: bool, lock: bool) {
        if self.len == 0 {
            return;
        }
        let bs = self.ent_step(ui.ctx());
        let p = pal(ui);
        let (area, r) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let bar = area.shrink2(Vec2::new(4.0, 6.0));
        let n = self.ent.vals.len();
        let len = self.len as f64;
        let y_of = |o: u64| bar.top() + (o as f64 / len).min(1.0) as f32 * bar.height();
        let at = |y: f32| (((y - bar.top()) / bar.height()).clamp(0.0, 1.0) as f64 * len) as u64;
        let pt = ui.painter_at(area);

        // khối cuối có thể ngắn hơn nên vị trí tính theo offset
        let mut pts: Vec<(f32, f32)> = (0..n).map(|i| (y_of(i as u64 * bs + bs / 2), self.ent.vals[i])).collect();
        if let (Some(&(_, a)), Some(&(_, z))) = (pts.first(), pts.last()) {
            pts.insert(0, (bar.top(), a));
            pts.push((bar.bottom(), z));
        }
        let x = |e: f32| bar.left() + e.max(0.0) / 8.0 * bar.width();
        let mut m = Mesh::default();
        for (i, &(y, e)) in pts.iter().enumerate() {
            let (right, col) = if graph { (x(e), p.accent.gamma_multiply(0.18)) } else { (bar.right(), heat(&p, e)) };
            m.colored_vertex(pos2(bar.left(), y), col);
            m.colored_vertex(pos2(right, y), col);
            if i > 0 {
                let k = (i * 2) as u32;
                m.add_triangle(k - 2, k - 1, k);
                m.add_triangle(k - 1, k + 1, k);
            }
        }
        pt.add(Shape::mesh(m));
        if graph {
            let line = pts.iter().map(|&(y, e)| pos2(x(e), y)).collect();
            pt.add(Shape::line(line, Stroke::new(1.5_f32, p.accent)));
        }

        // khung đoạn đang xem
        let y0 = y_of(self.top * self.bpr);
        let h = (y_of((self.top + self.vis_rows) * self.bpr) - y0).max(12.0);
        let y0 = y0.min(bar.bottom() - h);
        let view = Rect::from_min_size(pos2(area.left() + 1.0, y0), Vec2::new(area.width() - 2.0, h));
        pt.rect_filled(view, 4.0, p.text.gamma_multiply(0.12));
        pt.rect_stroke(view, 4.0, Stroke::new(1.0_f32, p.text.gamma_multiply(0.7)), StrokeKind::Inside);

        if let (false, true, Some(q)) = (lock, r.clicked() || r.dragged(), r.interact_pointer_pos()) {
            self.sel = at(q.y).min(self.len - 1) / bs * bs;
            self.anc = self.sel;
            self.nib = None;
            self.center = true;
            ui.ctx().request_repaint();
        }
        if let Some(q) = r.hover_pos() {
            let i = ((at(q.y).min(self.len - 1) / bs) as usize).min(n - 1);
            let e = self.ent.vals[i];
            let head = format!("{}{}", FMT[self.fmt].2, off(i as u64 * bs, self.fmt, 8));
            r.on_hover_ui_at_pointer(|ui| {
                ui.monospace(if e < 0.0 { format!("{head}  ·  …") } else { format!("{head}  ·  {e:.2}") });
                if e >= 0.0 {
                    ui.label(kind(e));
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::shannon;

    #[test]
    fn shannon_range() {
        assert!(shannon(&[0; 512]).abs() < 1e-6);
        let all: Vec<u8> = (0..=255).collect();
        assert!((shannon(&all) - 8.0).abs() < 1e-4);
    }
}
