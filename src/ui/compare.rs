// so sánh hai file: hộp thoại chọn file, thanh điều khiển, hai khung hex căn hàng, danh sách khác biệt, status
use eframe::egui::{self, pos2, Align, Align2, Color32, FontId, Key, Layout, Rect, Sense, Stroke, Vec2};

use super::widgets::short;
use crate::app::App;
use crate::model::{Cmp, Kind, Tab, MAXREG};
use crate::util::{off, pnum, sbyte, vis, FMT, RH};

// màu của từng loại: (nền ô, màu chữ / chấm)
fn tone(dark: bool, k: Kind) -> (Color32, Color32) {
    let c = |r, g, b, a| Color32::from_rgba_unmultiplied(r, g, b, a);
    match (dark, k) {
        (true, Kind::Replace) => (c(255, 165, 0, 56), Color32::from_rgb(255, 179, 71)),
        (true, Kind::Insert) => (c(80, 200, 120, 56), Color32::from_rgb(123, 224, 160)),
        (true, Kind::Delete) => (c(255, 100, 100, 56), Color32::from_rgb(255, 155, 155)),
        (false, Kind::Replace) => (c(255, 165, 0, 70), Color32::from_rgb(150, 80, 0)),
        (false, Kind::Insert) => (c(40, 170, 90, 60), Color32::from_rgb(10, 110, 50)),
        (false, Kind::Delete) => (c(230, 70, 70, 55), Color32::from_rgb(170, 30, 30)),
    }
}

// ---------- hộp thoại Compare files ----------

pub(crate) struct CmpDlg {
    a: usize,
    b: usize,
    start: String,
    len: String,
    detect: bool,
    err: Option<String>,
}

impl CmpDlg {
    pub(crate) fn new(cur: usize, n: usize) -> Self {
        let a = cur.min(n.saturating_sub(1));
        let b = if n > 1 { (a + 1) % n } else { 0 };
        CmpDlg { a, b, start: "0x0".into(), len: String::new(), detect: true, err: None }
    }
}

fn build(d: &CmpDlg, tabs: &[Tab]) -> Result<Cmp, String> {
    if d.a == d.b {
        return Err("Choose two different files".into());
    }
    let ta = tabs.get(d.a).ok_or("File A is gone")?;
    let tb = tabs.get(d.b).ok_or("File B is gone")?;
    let begin = if d.start.trim().is_empty() { 0 } else { pnum(d.start.trim()).ok_or("Invalid start offset")? };
    let len = if d.len.trim().is_empty() { None } else { Some(pnum(d.len.trim()).ok_or("Invalid length")?) };
    if len == Some(0) {
        return Err("Length must be at least 1".into());
    }
    Ok(Cmp::new(d.a, d.b, ta, tb, begin, len, d.detect))
}

// vẽ hộp thoại; trả về Some(Cmp) khi bấm Compare và hợp lệ
pub(crate) fn dialog(ctx: &egui::Context, slot: &mut Option<CmpDlg>, tabs: &[Tab]) -> Option<Cmp> {
    let mut d = slot.take()?;
    let (mut keep, mut go, mut cancel) = (true, false, false);
    egui::Window::new("Compare files").open(&mut keep).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.set_width(310.0);
        if tabs.len() < 2 {
            ui.label("Open at least two files to compare.");
            cancel = ui.button("Close").clicked();
            return;
        }
        let combo = |ui: &mut egui::Ui, id: &str, v: &mut usize| {
            let txt = tabs.get(*v).map_or(String::new(), |t| short(&t.name));
            egui::ComboBox::from_id_salt(id).width(210.0).selected_text(txt).show_ui(ui, |ui| {
                for (i, t) in tabs.iter().enumerate() {
                    ui.selectable_value(v, i, short(&t.name));
                }
            });
        };
        let mut enter = false;
        egui::Grid::new("cmp_grid").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
            ui.weak("File A");
            combo(ui, "cmp_a", &mut d.a);
            ui.end_row();
            ui.weak("File B");
            combo(ui, "cmp_b", &mut d.b);
            ui.end_row();
            ui.weak("Start");
            let r = ui.add(egui::TextEdit::singleline(&mut d.start).font(egui::TextStyle::Monospace).desired_width(210.0));
            enter |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.end_row();
            ui.weak("Length");
            let r = ui.add(
                egui::TextEdit::singleline(&mut d.len).font(egui::TextStyle::Monospace).hint_text("to end of file").desired_width(210.0),
            );
            enter |= r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            ui.end_row();
            ui.weak("Mode");
            ui.vertical(|ui| {
                ui.radio_value(&mut d.detect, true, "Detect insert and delete");
                ui.radio_value(&mut d.detect, false, "Same offsets (fast, replace only)");
            });
            ui.end_row();
        });
        ui.add_space(4.0);
        let (la, lb) = (tabs.get(d.a).map_or(0, |t| t.len), tabs.get(d.b).map_or(0, |t| t.len));
        ui.weak(format!("A {la} bytes  ·  B {lb} bytes  ·  0x…  0o…  or decimal"));
        if let Some(e) = &d.err {
            ui.colored_label(Color32::LIGHT_RED, e);
        }
        ui.horizontal(|ui| {
            go = ui.button("Compare").clicked() || enter;
            cancel = ui.button("Cancel").clicked();
        });
    });
    if go {
        match build(&d, tabs) {
            Ok(c) => return Some(c),
            Err(e) => d.err = Some(e),
        }
    }
    if keep && !cancel && !ctx.input(|i| i.key_pressed(Key::Escape)) {
        *slot = Some(d);
    }
    None
}

// ---------- thanh điều khiển phía trên ----------

pub(crate) fn bar(ui: &mut egui::Ui, c: &mut Cmp) {
    ui.horizontal(|ui| {
        let n = c.view.len();
        if ui.add_enabled(n > 0, egui::Button::new("Prev")).clicked() && n > 0 {
            c.pick((c.cur + n - 1) % n, true, true);
        }
        if ui.add_enabled(n > 0, egui::Button::new("Next")).clicked() && n > 0 {
            c.pick((c.cur + 1) % n, true, true);
        }
        ui.weak(if n == 0 { "No differences".to_string() } else { format!("{} of {}", c.cur + 1, n) });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut f = c.filt;
            let label = match f {
                None => format!("All types ({})", c.regs.len()),
                Some(k) => format!("{} ({})", k.name(), c.counts[k.idx()]),
            };
            egui::ComboBox::from_id_salt("cmp_show").selected_text(label).show_ui(ui, |ui| {
                if ui.selectable_label(f.is_none(), format!("All types ({})", c.regs.len())).clicked() {
                    f = None;
                }
                for k in Kind::ALL {
                    if ui.selectable_label(f == Some(k), format!("{} ({})", k.name(), c.counts[k.idx()])).clicked() {
                        f = Some(k);
                    }
                }
            });
            ui.weak("Show");
            if f != c.filt {
                c.filt = f;
                c.cur = 0;
                c.refilter();
                c.pick(0, true, true);
            }
        });
    });
}

// ---------- danh sách khác biệt (panel dưới) ----------

pub(crate) fn list(ui: &mut egui::Ui, c: &mut Cmp, ta: &Tab, tb: &Tab, fmt: usize) {
    let dark = ui.visuals().dark_mode;
    let dim = ui.visuals().weak_text_color();
    let (hr, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::hover());
    for (x, name) in [(26.0, "Type"), (110.0, "Offset A"), (230.0, "Offset B"), (350.0, "Len"), (420.0, "Change")] {
        ui.painter().text(pos2(hr.left() + x, hr.center().y), Align2::LEFT_CENTER, name, FontId::proportional(13.0), dim);
    }
    let n = c.view.len();
    if n == 0 {
        ui.weak(if c.done { "No differences" } else { "Comparing…" });
        return;
    }
    let mut sa = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if std::mem::take(&mut c.list_jump) {
        let rh = 22.0 + ui.spacing().item_spacing.y;
        sa = sa.vertical_scroll_offset((c.cur as f32 * rh - 2.0 * rh).max(0.0));
    }
    let font = FontId::monospace(13.0);
    let mut pick = None;
    sa.show_rows(ui, 22.0, n, |ui, range| {
        for i in range {
            let k = c.view[i] as usize;
            let r = &c.regs[k];
            let on = i == c.cur;
            let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
            let v = ui.visuals();
            let (selbg, selfg, hov, txt, wk) = (v.selection.bg_fill, v.selection.stroke.color, v.widgets.hovered.weak_bg_fill, v.text_color(), v.weak_text_color());
            let p = ui.painter_at(rect);
            if on {
                p.rect_filled(rect, 3.0, selbg);
            } else if resp.hovered() {
                p.rect_filled(rect, 3.0, hov);
            }
            let tcol = tone(dark, r.kind).1;
            let cy = rect.center().y;
            let (fg, fd) = if on { (selfg, selfg) } else { (txt, wk) };
            p.circle_filled(pos2(rect.left() + 14.0, cy), 4.0, tcol);
            p.text(pos2(rect.left() + 26.0, cy), Align2::LEFT_CENTER, r.kind.name(), FontId::proportional(13.0), fg);
            p.text(pos2(rect.left() + 110.0, cy), Align2::LEFT_CENTER, format!("{}{}", FMT[fmt].2, off(r.a, fmt, 8)), font.clone(), fd);
            p.text(pos2(rect.left() + 230.0, cy), Align2::LEFT_CENTER, format!("{}{}", FMT[fmt].2, off(r.b, fmt, 8)), font.clone(), fd);
            p.text(pos2(rect.left() + 350.0, cy), Align2::LEFT_CENTER, r.len.to_string(), font.clone(), fd);
            p.text(pos2(rect.left() + 420.0, cy), Align2::LEFT_CENTER, c.change(ta, tb, k), font.clone(), if on { selfg } else { tcol });
            if resp.clicked() {
                pick = Some(i);
            }
        }
    });
    if let Some(i) = pick {
        c.pick(i, true, false);
    }
}

// ---------- hai khung hex căn hàng (vùng giữa) ----------

pub(crate) fn view(ui: &mut egui::Ui, c: &mut Cmp, ta: &Tab, tb: &Tab, fmt: usize, enc: usize) {
    let avail = ui.available_rect_before_wrap();
    if !c.done {
        ui.add_space((avail.height() / 2.0 - 30.0).max(0.0));
        ui.vertical_centered(|ui| {
            ui.label(format!("Comparing…  {} differences so far", c.regs.len()));
            ui.add(egui::ProgressBar::new(c.progress()).desired_width(320.0).show_percentage());
        });
        return;
    }
    let font = FontId::monospace(13.0);
    let cw = ui.fonts(|f| f.glyph_width(&font, '0'));
    let dw = off(c.len_a.max(c.len_b), fmt, 8).len();
    let (sbw, tbh) = (12.0_f32, 22.0_f32);
    let pw = ((avail.width() - sbw) / 2.0).floor();
    let gap = cw;
    // 16 byte mỗi hàng nếu một khung đủ rộng, không thì 8
    let need = |n: usize| 8.0 + (dw as f32 + 2.0) * cw + n as f32 * 3.0 * cw + if n >= 16 { gap } else { 0.0 } + 2.0 * cw + n as f32 * cw + 8.0;
    let n: usize = if need(16) <= pw { 16 } else { 8 };
    let nn = n as u64;
    let total_rows = c.total.div_ceil(nn);
    let rows = (((avail.height() - tbh - RH) / RH).floor() as u64).max(1);
    let maxtop = total_rows.saturating_sub(rows);
    if let Some(v) = c.reveal.take() {
        c.top = (v / nn).saturating_sub(rows / 3);
    }

    let gr = Rect::from_min_max(avail.min, pos2(avail.right() - sbw, avail.bottom()));
    let sb = Rect::from_min_max(pos2(avail.right() - sbw, avail.top()), avail.max);
    let resp = ui.interact(gr, ui.id().with("cmp_grid"), Sense::click());
    if resp.hovered() {
        c.acc += ui.input(|i| i.raw_scroll_delta.y);
        let k = (c.acc / RH).trunc();
        c.acc -= k * RH;
        c.top = c.top.saturating_add_signed(-(k as i64));
    }
    let sr = ui.interact(sb, ui.id().with("cmp_sb"), Sense::click_and_drag());
    if let (true, Some(p)) = (sr.dragged() || sr.clicked(), sr.interact_pointer_pos()) {
        c.top = (((p.y - sb.top()) / sb.height()).clamp(0.0, 1.0) as f64 * maxtop as f64) as u64;
    }
    c.top = c.top.min(maxtop);

    let v0 = c.top * nn;
    let cells = c.cells(ta, tb, v0, rows * nn);
    let sel = c.sel_reg().unwrap_or(usize::MAX);

    // bấm vào ô khác biệt: chọn đoạn đó trong danh sách
    if resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let row = ((p.y - avail.top() - tbh - RH) / RH).floor();
            let s = (((p.x - avail.left()) / pw).max(0.0) as usize).min(1);
            let rel = p.x - (avail.left() + s as f32 * pw) - 8.0 - (dw as f32 + 2.0) * cw;
            if row >= 0.0 && rel >= 0.0 {
                let col = (if n >= 16 && rel > 24.0 * cw + gap / 2.0 { (rel - gap) / (3.0 * cw) } else { rel / (3.0 * cw) }).floor();
                if col >= 0.0 && (col as usize) < n {
                    if let Some(cell) = cells.get(row as usize * n + col as usize) {
                        if cell.reg != usize::MAX {
                            if let Some(pos) = c.view.iter().position(|&k| k as usize == cell.reg) {
                                c.pick(pos, false, true);
                            }
                        }
                    }
                }
            }
        }
    }

    let dark = ui.visuals().dark_mode;
    let rgb = |l: [u8; 3], d: [u8; 3]| {
        let [r, g, b] = if dark { d } else { l };
        Color32::from_rgb(r, g, b)
    };
    let (hd, off_c, dim, line, bar, bd) = (
        rgb([0x18, 0x5F, 0xA5], [0x85, 0xB7, 0xEB]), // chữ "Hex", tiêu đề cột
        rgb([0x4F, 0x4F, 0x4A], [0xB4, 0xB4, 0xAE]), // cột offset
        rgb([0x9A, 0x9A, 0x94], [0x6F, 0x6F, 0x6F]), // byte 00 và ô trống
        rgb([0xC9, 0xC9, 0xC2], [0x4A, 0x4A, 0x4A]), // vạch chia 8 byte
        rgb([0xF1, 0xF1, 0xEF], [0x26, 0x26, 0x26]), // nền hàng tiêu đề
        rgb([0xD9, 0xD9, 0xD4], [0x3A, 0x3A, 0x3A]), // viền dưới hàng tiêu đề
    );
    let (fg, hl) = {
        let vs = ui.visuals();
        (vs.text_color(), vs.selection.stroke.color)
    };
    for s in 0..2usize {
        let x0 = avail.left() + s as f32 * pw;
        let p = ui.painter_at(Rect::from_min_size(pos2(x0, avail.top()), Vec2::new(pw, avail.height())));
        let (name, len) = if s == 0 { (&c.na, c.len_a) } else { (&c.nb, c.len_b) };
        p.rect_filled(Rect::from_min_size(pos2(x0, avail.top()), Vec2::new(pw, tbh)), 0.0, bar);
        p.text(
            pos2(x0 + 8.0, avail.top() + tbh / 2.0),
            Align2::LEFT_CENTER,
            format!("{} · {}", if s == 0 { "A" } else { "B" }, short(name)),
            FontId::proportional(13.0),
            fg,
        );
        p.text(pos2(x0 + pw - 8.0, avail.top() + tbh / 2.0), Align2::RIGHT_CENTER, format!("{len} bytes"), FontId::proportional(13.0), dim);
        let hy = avail.top() + tbh;
        p.rect_filled(Rect::from_min_size(pos2(x0, hy), Vec2::new(pw, RH)), 0.0, bar);
        p.hline(x0..=x0 + pw, hy + RH, Stroke::new(1.0_f32, bd));
        let (gx, hx) = (x0 + 8.0, x0 + 8.0 + (dw as f32 + 2.0) * cw);
        let cx = |k: usize| hx + k as f32 * 3.0 * cw + if k >= 8 { gap } else { 0.0 };
        let ax = hx + n as f32 * 3.0 * cw + if n >= 16 { gap } else { 0.0 } + cw;
        p.text(pos2(gx, hy), Align2::LEFT_TOP, &FMT[fmt].0[..3], font.clone(), hd);
        for k in 0..n {
            p.text(pos2(cx(k), hy), Align2::LEFT_TOP, format!("{k:02X}"), font.clone(), hd);
        }
        p.text(pos2(ax, hy), Align2::LEFT_TOP, "Text", font.clone(), hd);
        if n >= 16 {
            p.vline(hx + 23.5 * cw + gap / 2.0, hy + 2.0..=hy + RH - 2.0, Stroke::new(1.0_f32, line));
        }
        if s == 1 {
            p.vline(x0, avail.top()..=avail.bottom(), Stroke::new(1.0_f32, bd));
        }
        for r in 0..rows as usize {
            let i0 = r * n;
            if i0 >= cells.len() {
                break;
            }
            let y = hy + RH + r as f32 * RH;
            let (oa, ob) = c.offs(v0 + i0 as u64);
            p.text(pos2(gx, y), Align2::LEFT_TOP, off(if s == 0 { oa } else { ob }, fmt, dw), font.clone(), off_c);
            let mut txt = String::new();
            for k in 0..n {
                let Some(cell) = cells.get(i0 + k) else { break };
                let x = cx(k);
                let byte = if s == 0 { cell.a } else { cell.b };
                let rect = Rect::from_min_size(pos2(x - cw * 0.25, y), Vec2::new(2.5 * cw, RH));
                // chỉ tô loại đang được lọc
                let kd = cell.kind.filter(|k| c.filt.is_none() || c.filt == Some(*k));
                let tc = kd.map(|k| tone(dark, k));
                if let Some((bg, _)) = tc {
                    p.rect_filled(rect, 3.0, bg);
                }
                if cell.reg == sel {
                    p.hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(2.0_f32, hl));
                }
                match byte {
                    None => {
                        p.text(pos2(x, y), Align2::LEFT_TOP, "--", font.clone(), dim);
                        txt.push(' ');
                    }
                    Some(b) => {
                        let col = tc.map_or(if b == 0 { dim } else { fg }, |t| t.1);
                        p.text(pos2(x, y), Align2::LEFT_TOP, format!("{b:02X}"), font.clone(), col);
                        txt.push(vis(sbyte(b, enc)));
                    }
                }
            }
            p.text(pos2(ax, y), Align2::LEFT_TOP, txt, font.clone(), fg);
        }
    }

    let th = 24.0;
    let ty = sb.top() + (c.top as f64 / maxtop.max(1) as f64) as f32 * (sb.height() - th);
    let vs = ui.visuals();
    ui.painter().rect_filled(sb, 0.0, vs.extreme_bg_color);
    ui.painter().rect_filled(Rect::from_min_size(pos2(sb.left() + 2.0, ty), Vec2::new(sbw - 4.0, th)), 3.0, vs.widgets.inactive.bg_fill);
}

// ---------- thanh status ----------

pub(crate) fn status(ui: &mut egui::Ui, c: &Cmp, fmt: usize, stale: bool) {
    let kv = |ui: &mut egui::Ui, k: &str, v: String| {
        ui.weak(k);
        ui.label(v);
    };
    if !c.done {
        ui.label(format!("Comparing… {:.0}%", c.progress() * 100.0));
    } else if let Some(r) = c.sel_reg().map(|k| &c.regs[k]) {
        kv(ui, "Type", r.kind.name().to_string());
        ui.separator();
        kv(ui, "Offset A", format!("{}{}", FMT[fmt].2, off(r.a, fmt, 1)));
        ui.separator();
        kv(ui, "Offset B", format!("{}{}", FMT[fmt].2, off(r.b, fmt, 1)));
        ui.separator();
        kv(ui, "Selected", format!("{} bytes", r.len));
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if let Some(e) = &c.err {
            ui.colored_label(Color32::LIGHT_RED, e);
        }
        if stale {
            ui.colored_label(Color32::ORANGE, "Files changed since comparison, compare again");
        }
        if c.capped {
            ui.colored_label(Color32::ORANGE, format!("Stopped after {MAXREG} differences"));
        }
        if c.done {
            let n = |k: Kind| c.counts[k.idx()];
            ui.label(format!("{} differences ({} replace · {} insert · {} delete)", c.regs.len(), n(Kind::Replace), n(Kind::Insert), n(Kind::Delete)));
        }
    });
}

impl App {
    // tab so sánh k đã cũ so với nội dung hai tab hiện tại chưa
    pub(crate) fn cmp_stale(&self, k: usize) -> bool {
        self.cmps.get(k).is_some_and(|c| c.stale(self.tabs.get(c.ia), self.tabs.get(c.ib)))
    }
}
