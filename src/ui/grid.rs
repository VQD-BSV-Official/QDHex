use eframe::egui::{self, pos2, Align2, CornerRadius, FontId, Key, Rect, Sense, Stroke, StrokeKind, Vec2};
use crate::util::{ENC, FMT, decode, enc_char, off, sbyte};
use crate::model::Tab;
use super::widgets::{MENU_W, menu_w, mi, pal};

const RH: f32 = 24.0; // chiều cao một hàng của lưới hex (compare.rs vẫn dùng util::RH)

// phân loại byte để tô màu: 0 = 00, 1 = in được, 2 = điều khiển, 3 = >= 0x80
fn cls(b: u8) -> u8 {
    match b {
        0 => 0,
        0x20..=0x7E => 1,
        0x80..=0xFF => 3,
        _ => 2,
    }
}

impl Tab {
    pub(crate) fn grid(&mut self, ui: &mut egui::Ui, lock: bool, n: u64, cols: usize) {
        if self.f.is_none() && !self.untitled {
            ui.centered_and_justified(|ui| ui.weak("Ctrl+O to open a file"));
            return;
        }
        // đổi số byte mỗi hàng: giữ nguyên vị trí đang xem
        if self.bpr != n {
            if self.bpr > 0 {
                self.top = self.top * self.bpr / n;
            }
            self.bpr = n;
        }
        let nc = n as usize;
        let (show_hex, show_txt) = (cols != 2, cols != 1);
        if !show_txt {
            self.ascii = false;
        } else if !show_hex {
            self.ascii = true;
            self.nib = None;
        }
        let font = FontId::monospace(14.0);
        let cw = ui.fonts(|f| f.glyph_width(&font, '0'));
        let dw = off(self.len.saturating_sub(1), self.fmt, 8).len(); // cột offset co giãn theo kích thước file
        let avail = ui.available_rect_before_wrap();
        let sbw = 12.0;
        let total = (self.len + self.untitled as u64).div_ceil(n);
        // hàng dữ liệu mỗi sector; 0 = không chia (cả khi sector không chia hết cho số byte mỗi hàng)
        let rps = if self.ss >= n && self.ss % n == 0 { self.ss / n } else { 0 };
        // vị trí tính từ mép trái cột offset; cứ 8 byte cách thêm một ô
        let rhx = (dw as f32 + 2.5) * cw;
        let rcx = |c: usize| c as f32 * 3.0 * cw + (c / 8) as f32 * cw;
        let rax = rhx + if show_hex { rcx(nc - 1) + 5.0 * cw } else { 0.0 };
        let ename = format!("Text · {} ▾", ENC[self.enc].1);
        let ew = (ename.chars().count() as f32 + 1.0) * cw;
        let content = 32.0 + if show_txt { rax + (n as f32 * cw).max(ew) } else { rax - 3.0 * cw };
        let maxx = (content - (avail.width() - sbw)).max(0.0);
        let hbar = if maxx > 0.0 { sbw } else { 0.0 };
        self.xoff = self.xoff.clamp(0.0, maxx);
        let pl = pal(ui);
        let rows = (((avail.height() - hbar) / RH) as u64).saturating_sub(1).max(1);
        let vis = |t: u64| slots(t, rows, total, rps).iter().filter(|s| !s.0).count() as u64;
        let mut maxtop = total.saturating_sub(rows);
        while rps > 0 && maxtop + 1 < total && maxtop + vis(maxtop) < total {
            maxtop += 1; // dải sector chiếm bớt ô nên trang cuối có ít hàng dữ liệu hơn
        }
        let gr = Rect::from_min_max(avail.min, pos2(avail.right() - sbw, avail.bottom() - hbar));
        let sb = Rect::from_min_max(pos2(avail.right() - sbw, avail.top()), avail.max);

        let r = ui.interact(gr, ui.id().with("g"), Sense::click_and_drag());
        if r.hovered() {
            self.acc += ui.input(|i| i.raw_scroll_delta.y);
            let step = (self.acc / RH).trunc();
            self.acc -= step * RH;
            self.top = self.top.saturating_add_signed(-(step as i64));
            self.xoff = (self.xoff - ui.input(|i| i.raw_scroll_delta.x)).clamp(0.0, maxx); // Shift + lăn chuột
        }
        let sr = ui.interact(sb, ui.id().with("sb"), Sense::click_and_drag());
        if let (true, Some(p)) = (sr.dragged() || sr.clicked(), sr.interact_pointer_pos()) {
            // f64: kéo thumb chỉ cần chính xác tương đối, vị trí chính xác đã có Go to
            self.top = (((p.y - sb.top()) / sb.height()).clamp(0.0, 1.0) as f64 * maxtop as f64) as u64;
        }
        // thanh cuộn ngang
        let xb = Rect::from_min_max(pos2(avail.left(), avail.bottom() - hbar), pos2(gr.right(), avail.bottom()));
        let xr = ui.interact(xb, ui.id().with("xb"), Sense::click_and_drag());
        let xw = (xb.width() * xb.width() / content).max(28.0).min(xb.width());
        if let (true, Some(p)) = (maxx > 0.0 && (xr.dragged() || xr.clicked()), xr.interact_pointer_pos()) {
            self.xoff = ((p.x - xb.left() - xw / 2.0) / (xb.width() - xw).max(1.0)).clamp(0.0, 1.0) * maxx;
        }
        let gx = avail.left() + 16.0 - self.xoff;
        let hr = ui.interact(
            Rect::from_min_size(pos2(gx, avail.top()), Vec2::new(dw as f32 * cw, RH)),
            ui.id().with("oh"),
            Sense::click(),
        );
        if hr.clicked() {
            self.fmt = (self.fmt + 1) % 3;
            ui.ctx().request_repaint();
        }
        let press = r.hovered() && ui.input(|i| i.pointer.primary_pressed());
        if press || r.dragged() {
            if let Some(p) = ui.input(|i| i.pointer.interact_pos()) {
                let row = ((p.y - avail.top()) / RH).floor() as i64 - 1;
                let (hx, ax) = (gx + rhx, gx + rax);
                let in_txt = show_txt && (!show_hex || p.x >= ax);
                let col = if in_txt {
                    ((p.x - ax) / cw).max(0.0) as u64
                } else {
                    // mỗi nhóm 8 byte rộng 25 ô (kể cả khoảng cách nhóm)
                    let u = (p.x - hx).max(0.0);
                    let grp = (u / (25.0 * cw)).floor();
                    grp as u64 * 8 + (((u - grp * 25.0 * cw) / (3.0 * cw)) as u64).min(7)
                }
                .min(n - 1);
                if !(press && (row < 0 || p.x < hx)) {
                    if r.dragged() {
                        // kéo ra ngoài vùng lưới thì tự cuộn
                        if row < 0 {
                            self.top = self.top.saturating_sub(1);
                        } else if row >= rows as i64 {
                            self.top += 1;
                        }
                        ui.ctx().request_repaint();
                    }
                    let sl = slots(self.top, rows, total, rps);
                    let k = row.clamp(0, rows as i64 - 1) as usize;
                    // bấm vào dải sector thì lấy hàng dữ liệu liền sau
                    let dr = sl.iter().skip(k).chain(sl.iter().rev()).find(|s| !s.0).map_or(self.top, |s| s.1);
                    let i = (dr * n + col).min(self.maxsel());
                    self.sel = i;
                    if press {
                        if !ui.input(|i| i.modifiers.shift) {
                            self.anc = i; // Shift+click giữ nguyên neo để mở rộng vùng chọn
                        }
                        self.ascii = in_txt;
                        self.note = None;
                    }
                    self.nib = None;
                }
            }
        }

        let mut follow = false;
        let kb = ui.ctx().wants_keyboard_input(); // đang gõ trong ô nhập (Find, Go to...)
        if self.goto.is_none() && !lock && !kb {
            let (mut d, mut sh) = (0i64, false);
            ui.input(|i| {
                sh = i.modifiers.shift;
                let pg = (n * rows) as i64;
                for (k, v) in [
                    (Key::ArrowLeft, -1i64),
                    (Key::ArrowRight, 1),
                    (Key::ArrowUp, -(n as i64)),
                    (Key::ArrowDown, n as i64),
                    (Key::PageUp, -pg),
                    (Key::PageDown, pg),
                ] {
                    if i.key_pressed(k) {
                        d += v;
                    }
                }
            });
            if d != 0 {
                self.sel = self.sel.saturating_add_signed(d).min(self.maxsel());
                if !sh {
                    self.anc = self.sel;
                }
                self.nib = None;
                follow = true;
            }
            let (typed, esc) = ui.input(|i| {
                let t: String = i
                    .events
                    .iter()
                    .filter_map(|e| if let egui::Event::Text(t) = e { Some(t.as_str()) } else { None })
                    .collect();
                (t, i.key_pressed(Key::Escape))
            });
            if esc {
                self.nib = None;
            }
            let (del, bs) = ui.input(|i| (i.key_pressed(Key::Delete), i.key_pressed(Key::Backspace)));
            if del || bs {
                self.delete(bs);
                ui.ctx().request_repaint();
            }
            // egui gửi Ctrl+Shift+C cũng là Event::Copy nên phân biệt bằng Shift
            let (copy, cut, shift) = ui.input(|i| {
                let has = |w: egui::Event| i.events.contains(&w);
                (has(egui::Event::Copy), has(egui::Event::Cut), i.modifiers.shift)
            });
            if copy {
                ui.ctx().copy_text(if shift { self.offset_text() } else { self.copy() });
            }
            if cut {
                if let Some(s) = self.cut() {
                    ui.ctx().copy_text(s);
                    ui.ctx().request_repaint();
                }
            }
            if self.ascii {
                // gõ thẳng vào cột text: mỗi ký tự ghi một hoặc vài byte theo encoding đang chọn
                for c in typed.chars().filter(|c| !c.is_control()) {
                    let mut u = vec![];
                    enc_char(c, self.enc, &mut u);
                    for x in u {
                        self.put(self.sel, x);
                        self.sel = (self.sel + 1).min(self.maxsel());
                        self.anc = self.sel;
                        follow = true;
                    }
                }
            } else {
                for d in typed.chars().filter_map(|c| c.to_digit(16)) {
                    match self.nib.take() {
                        Some(h) => {
                            self.put(self.sel, (h << 4 | d) as u8);
                            self.sel = (self.sel + 1).min(self.maxsel());
                            self.anc = self.sel;
                            follow = true;
                        }
                        None => self.nib = Some(d),
                    }
                }
            }
            let pasted: Vec<String> = ui.input(|i| {
                i.events.iter().filter_map(|e| if let egui::Event::Paste(s) = e { Some(s.clone()) } else { None }).collect()
            });
            for s in pasted {
                self.paste_text(&s);
            }
        }
        follow |= std::mem::take(&mut self.reveal);
        if std::mem::take(&mut self.center) {
            self.top = (self.sel / n).saturating_sub(rows / 2);
        }
        if follow {
            let sr = self.sel / n;
            if sr < self.top {
                self.top = sr;
            } else if rps == 0 {
                if sr >= self.top + rows {
                    self.top = sr + 1 - rows;
                }
            } else {
                while sr >= self.top + vis(self.top) {
                    self.top += 1;
                }
            }
        }
        self.top = self.top.min(maxtop);
        self.vis_rows = rows;
        if follow && maxx > 0.0 {
            // cuộn ngang để thấy ô đang chọn
            let c = (self.sel % n) as usize;
            let (a, b) = if self.ascii { (rax + c as f32 * cw, cw) } else { (rhx + rcx(c), 2.0 * cw) };
            let (a, b) = (a + 16.0, a + 16.0 + b);
            self.xoff = self.xoff.min(a - cw).max(b + cw - gr.width()).clamp(0.0, maxx);
        }
        let gx = avail.left() + 16.0 - self.xoff;
        let (hx, ax) = (gx + rhx, gx + rax);
        let cx = |c: usize| hx + rcx(c);

        let sl = slots(self.top, rows, total, rps);
        let start = self.top * n;
        let want = (sl.iter().filter(|s| !s.0).count() as u64 * n).min(self.len.saturating_sub(start)) as usize;
        let (buf, fl, e) = self.chunk2(start, want, true);
        let got = want;
        self.err = e;

        // UTF-8 (nhiều byte): giải mã cả cửa sổ, đọc lùi/tiến vài byte để ký tự bị cắt ngang hàng vẫn đúng
        let pre = start.min(4) as usize;
        let cells = (self.enc == 1).then(|| decode(&self.bytes(start - pre as u64, pre + want + 4), self.enc));
        let pt = ui.painter_at(Rect::from_min_max(avail.min, pos2(gr.right(), avail.bottom())));
        let (lo, hi) = (self.sel.min(self.anc), self.sel.max(self.anc));
        let hover = ui.input(|i| i.pointer.hover_pos()).filter(|h| gr.contains(*h));
        let selc = (self.sel % n) as usize;

        // hàng tiêu đề
        let hdr = Rect::from_min_size(avail.min, Vec2::new(gr.width(), RH));
        pt.rect_filled(hdr, 0.0, pl.panel);
        pt.hline(avail.left()..=gr.right(), hdr.bottom(), Stroke::new(1.0_f32, pl.line));
        let hc = hdr.center().y;
        pt.text(pos2(gx, hc), Align2::LEFT_CENTER, &FMT[self.fmt].0[..3], font.clone(), if hr.hovered() { pl.accent_fg } else { pl.accent });
        for c in (0..nc).filter(|_| show_hex) {
            let x = cx(c);
            if c == selc {
                pt.rect_filled(Rect::from_min_size(pos2(x - cw * 0.25, hdr.top() + 3.0), Vec2::new(2.5 * cw, RH - 6.0)), 4.0, pl.accent_bg);
            }
            pt.text(pos2(x, hc), Align2::LEFT_CENTER, format!("{c:02X}"), font.clone(), if c == selc { pl.accent_fg } else { pl.dim });
        }
        let eh = ui.id().with("enc");
        let erect = Rect::from_min_size(pos2(ax - 6.0, avail.top()), Vec2::new(ew, RH));
        let er = ui.interact(if show_txt { erect.intersect(gr) } else { Rect::NOTHING }, eh, Sense::click());
        if er.hovered() {
            pt.rect_filled(er.rect.shrink2(Vec2::new(0.0, 3.0)), 5.0, pl.hover);
        }
        if show_txt {
            pt.text(pos2(ax, hc), Align2::LEFT_CENTER, ename, font.clone(), pl.accent);
        }
        if er.clicked() {
            ui.memory_mut(|m| m.toggle_popup(eh));
        }
        egui::popup_below_widget(ui, eh, &er, egui::PopupCloseBehavior::CloseOnClick, |ui| {
            menu_w(ui, MENU_W);
            for (i, e) in ENC.iter().enumerate() {
                let ico = (self.enc == i).then(|| egui::include_image!("../../assets/icons/check.svg"));
                if mi(ui, ico, e.0, "") {
                    self.enc = i;
                }
            }
        });

        // vùng chọn vẽ liền theo hàng, snap pixel để không lộ khe/seam; chỉ bo các góc lồi
        let ppp = ui.ctx().pixels_per_point();
        let sn = |v: f32| (v * ppp).round() / ppp;
        let (lr, hr) = (lo / n, hi / n);
        let ex = |r: u64| (lr..=hr).contains(&r).then(|| (if r == lr { (lo % n) as usize } else { 0 }, if r == hr { (hi % n) as usize } else { nc - 1 }));
        let span = |asc: bool, q: (usize, usize)| if asc { (ax + q.0 as f32 * cw, ax + (q.1 + 1) as f32 * cw) } else { (cx(q.0) - cw * 0.25, cx(q.1) + cw * 2.25) };
        let grp = Stroke::new(1.0_f32, pl.line.gamma_multiply(0.7));
        for (si, &(band, dr)) in sl.iter().enumerate() {
            let y = avail.top() + (si + 1) as f32 * RH;
            if band {
                // dải tiêu đề sector
                let ss = self.ss;
                pt.rect_filled(Rect::from_min_size(pos2(avail.left(), y), Vec2::new(gr.width(), RH)), 0.0, pl.panel);
                pt.hline(avail.left()..=gr.right(), y, Stroke::new(1.0_f32, pl.accent.gamma_multiply(0.45)));
                let t = format!("Sector {dr}  ·  {}{}  ·  {ss} bytes", FMT[self.fmt].2, off(dr * ss, self.fmt, dw));
                pt.text(pos2(gx, y + RH / 2.0), Align2::LEFT_CENTER, t, FontId::proportional(13.0), pl.accent);
                continue;
            }
            let o = dr * n;
            if o >= self.len + self.untitled as u64 {
                break;
            }
            let row = Rect::from_min_max(pos2(avail.left(), y), pos2(gr.right(), y + RH));
            let cur = self.sel / n == dr;
            if cur {
                pt.rect_filled(row, 0.0, pl.accent.gamma_multiply(0.07));
                pt.rect_filled(Rect::from_min_size(row.min, Vec2::new(2.5, RH)), 0.0, pl.accent);
            } else if hover.is_some_and(|h| row.contains(h)) {
                pt.rect_filled(row, 0.0, pl.hover.gamma_multiply(0.45));
            } else if dr % 2 == 1 {
                pt.rect_filled(row, 0.0, pl.text.gamma_multiply(0.018));
            }
            // vạch chia nhóm 8 byte và vạch ngăn cột text
            for c in (8..nc).step_by(8).filter(|_| show_hex) {
                pt.vline(cx(c) - cw, y..=y + RH, grp);
            }
            pt.vline(ax - cw * 0.9, y..=y + RH, grp);
            let cy = y + RH / 2.0;
            pt.text(pos2(gx, cy), Align2::LEFT_CENTER, off(o, self.fmt, dw), font.clone(), if cur { pl.accent_fg } else { pl.dim });
            if let Some(e) = ex(dr) {
                // hàng liền kề trên màn hình (dải sector chen giữa thì không tính là liền)
                let p = (dr > 0 && !(rps > 0 && dr % rps == 0)).then(|| ex(dr - 1)).flatten();
                let n = (!(rps > 0 && (dr + 1) % rps == 0)).then(|| ex(dr + 1)).flatten();
                for asc in [false, true].into_iter().filter(|&a| if a { show_txt } else { show_hex }) {
                    let m = span(asc, e);
                    let (p, n) = (p.map(|q| span(asc, q)), n.map(|q| span(asc, q)));
                    let k = |b: bool| if b { 4 } else { 0 };
                    let rad = CornerRadius {
                        nw: k(p.map_or(true, |p| p.0 > m.0)),
                        ne: k(p.map_or(true, |p| p.1 < m.1)),
                        se: k(n.map_or(true, |n| n.1 < m.1)),
                        sw: k(n.map_or(true, |n| n.0 > m.0)),
                    };
                    pt.rect_filled(Rect::from_min_max(pos2(sn(m.0), sn(y)), pos2(sn(m.1), sn(y + RH))), rad, pl.accent.gamma_multiply(0.28));
                }
            }
            for c in 0..n {
                let i = o + c;
                if i > self.len || (i == self.len && !(self.untitled && i == self.sel)) {
                    break;
                }
                let k = ((dr - self.top) * n + c) as usize;
                let b = (k < got).then(|| buf[k]);
                let md = fl.get(k).copied().unwrap_or(false); // byte đã sửa / chèn
                let (hxp, axp) = (cx(c as usize), ax + c as f32 * cw);
                let hrect = Rect::from_min_size(pos2(hxp - cw * 0.25, y + 1.0), Vec2::new(2.5 * cw, RH - 2.0));
                let arect = Rect::from_min_size(pos2(axp, y + 1.0), Vec2::new(cw, RH - 2.0));
                let insel = (lo..=hi).contains(&i);
                if let Some(j) = self.marks.iter().position(|m| (m.0..=m.1).contains(&i)) {
                    const C: [[u8; 3]; 5] = [[232, 161, 0], [34, 160, 107], [196, 69, 155], [123, 97, 255], [224, 83, 61]];
                    let [r, g, b] = C[j % 5];
                    for (show, rc) in [(show_hex, hrect), (show_txt, arect)] {
                        if show {
                            pt.rect_filled(rc, 0.0, egui::Color32::from_rgb(r, g, b).gamma_multiply(0.4));
                        }
                    }
                }
                if md && show_hex {
                    pt.rect_filled(hrect, 4.0, pl.amber.gamma_multiply(0.14));
                }
                if md && show_txt {
                    pt.rect_filled(arect, 3.0, pl.amber.gamma_multiply(0.14));
                }
                if i == self.sel {
                    let hl = pl.accent.gamma_multiply(0.3);
                    for (show, r) in [(show_hex, hrect), (show_txt, arect)] {
                        if show {
                            pt.rect_filled(r, 4.0, hl);
                        }
                    }
                    // viền sáng ở cột đang nhập, mờ hơn ở cột còn lại
                    let (hs, asc) = if self.ascii { (0.3, 1.0) } else { (1.0, 0.3) };
                    if show_hex {
                        pt.rect_stroke(hrect, 4.0, Stroke::new(1.2_f32, pl.accent.gamma_multiply(hs)), StrokeKind::Inside);
                    }
                    if show_txt {
                        pt.rect_stroke(arect, 4.0, Stroke::new(1.2_f32, pl.accent.gamma_multiply(asc)), StrokeKind::Inside);
                    }
                }
                let editing = i == self.sel && self.nib.is_some();
                let txt = match (i == self.sel, self.nib, b) {
                    (true, Some(h), _) => format!("{h:X}_"),
                    _ if i >= self.len => String::new(),
                    (_, _, Some(b)) => format!("{b:02X}"),
                    _ => "??".into(),
                };
                let kind = b.map_or(1, cls);
                let col = match kind {
                    _ if editing => pl.accent_fg,
                    _ if md => pl.amber,
                    0 if insel => pl.dim,
                    0 => pl.faint,
                    1 => pl.text,
                    2 => pl.ctrl,
                    _ => pl.high,
                };
                if show_hex {
                    pt.text(pos2(hxp, cy), Align2::LEFT_CENTER, txt, font.clone(), col);
                }
                if i >= self.len || !show_txt {
                    continue;
                }
                let ch = if let Some(cs) = &cells {
                    cs.get(pre + (i - start) as usize).copied().unwrap_or('.')
                } else {
                    b.map_or('?', |b| sbyte(b, self.enc))
                };
                // ký tự thật (kể cả chữ có dấu ở UTF-8) dùng màu chữ; chấm thay thế mới mờ theo loại byte
                let tc = if md {
                    pl.amber
                } else if kind == 1 || !matches!(ch, '.' | '·') {
                    pl.text
                } else if kind == 0 {
                    pl.faint
                } else {
                    col.gamma_multiply(0.75)
                };
                pt.text(pos2(axp, cy), Align2::LEFT_CENTER, ch, font.clone(), tc);
            }
        }

        if maxx > 0.0 {
            let pb = ui.painter_at(xb);
            pb.rect_filled(xb, 0.0, pl.bg);
            let tx = xb.left() + self.xoff / maxx * (xb.width() - xw);
            let act = xr.hovered() || xr.dragged();
            pb.rect_filled(Rect::from_min_size(pos2(tx, xb.top() + 3.0), Vec2::new(xw, sbw - 6.0)), 3.0, if act { pl.dim } else { pl.faint });
        }
        let pt = ui.painter_at(avail);

        // thanh cuộn mảnh
        if maxtop > 0 {
            let th = (sb.height() * rows as f32 / total.max(1) as f32).clamp(28.0, sb.height());
            let ty = sb.top() + (self.top as f64 / maxtop as f64) as f32 * (sb.height() - th);
            let act = sr.hovered() || sr.dragged();
            pt.rect_filled(Rect::from_min_size(pos2(sb.left() + 3.0, ty), Vec2::new(sbw - 6.0, th)), 3.0, if act { pl.dim } else { pl.faint });
        }
    }
}

// các ô hiển thị từ hàng dữ liệu `top`: (true, s) = dải tiêu đề sector s, (false, r) = hàng dữ liệu r
fn slots(top: u64, rows: u64, total: u64, rps: u64) -> Vec<(bool, u64)> {
    let (mut v, mut r, mut band) = (Vec::with_capacity(rows as usize), top, rps > 0);
    while (v.len() as u64) < rows && r < total {
        if band && r % rps == 0 {
            v.push((true, r / rps));
            band = false;
        } else {
            v.push((false, r));
            r += 1;
            band = rps > 0;
        }
    }
    v
}
