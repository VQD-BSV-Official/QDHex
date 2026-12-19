use eframe::egui::{self, pos2, Align2, Color32, FontId, Key, Rect, Sense, Vec2};
use crate::util::{ENC, FMT, RH, decode, enc_char, off, sbyte};
use crate::model::Tab;
use super::widgets::{MENU_W, menu_w, mi};

impl Tab {
    pub(crate) fn grid(&mut self, ui: &mut egui::Ui, lock: bool) {
        if self.f.is_none() && !self.untitled {
            ui.centered_and_justified(|ui| ui.weak("Ctrl+O to open a file"));
            return;
        }
        let font = FontId::monospace(14.0);
        let cw = ui.fonts(|f| f.glyph_width(&font, '0'));
        let dw = off(self.len.saturating_sub(1), self.fmt, 8).len(); // cột offset co giãn theo kích thước file
        let avail = ui.available_rect_before_wrap();
        let sbw = 12.0;
        let (gx, total) = (avail.left() + 8.0, (self.len + self.untitled as u64).div_ceil(16));
        let rps = if self.ss >= 16 { self.ss / 16 } else { 0 }; // hàng dữ liệu mỗi sector; 0 = không chia sector
        let hx = gx + (dw as f32 + 2.0) * cw;
        let gap = cw; // khoảng cách thêm giữa byte 07 và 08
        let ax = hx + 50.0 * cw + gap;
        let cx = |c: usize| hx + c as f32 * 3.0 * cw + if c >= 8 { gap } else { 0.0 };
        let dark = ui.visuals().dark_mode;
        let rgb = |l: [u8; 3], d: [u8; 3]| {
            let [r, g, b] = if dark { d } else { l };
            Color32::from_rgb(r, g, b)
        };
        let (hd, off_c, dim, line, bar, bd) = (
            rgb([0x18, 0x5F, 0xA5], [0x85, 0xB7, 0xEB]), // chữ "Hex", tiêu đề cột 00..0F
            rgb([0x4F, 0x4F, 0x4A], [0xB4, 0xB4, 0xAE]), // cột offset
            rgb([0x9A, 0x9A, 0x94], [0x6F, 0x6F, 0x6F]), // byte 00
            rgb([0xC9, 0xC9, 0xC2], [0x4A, 0x4A, 0x4A]), // vạch chia 8 byte
            rgb([0xF1, 0xF1, 0xEF], [0x26, 0x26, 0x26]), // nền hàng tiêu đề
            rgb([0xD9, 0xD9, 0xD4], [0x3A, 0x3A, 0x3A]), // viền dưới hàng tiêu đề
        );
        let rows = ((avail.height() / RH) as u64).saturating_sub(1).max(1);
        let vis = |t: u64| slots(t, rows, total, rps).iter().filter(|s| !s.0).count() as u64;
        let mut maxtop = total.saturating_sub(rows);
        while rps > 0 && maxtop + 1 < total && maxtop + vis(maxtop) < total {
            maxtop += 1; // dải sector chiếm bớt ô nên trang cuối có ít hàng dữ liệu hơn
        }
        let gr = Rect::from_min_max(avail.min, pos2(avail.right() - sbw, avail.bottom()));
        let sb = Rect::from_min_max(pos2(avail.right() - sbw, avail.top()), avail.max);

        let r = ui.interact(gr, ui.id().with("g"), Sense::click_and_drag());
        if r.hovered() {
            self.acc += ui.input(|i| i.raw_scroll_delta.y);
            let n = (self.acc / RH).trunc();
            self.acc -= n * RH;
            self.top = self.top.saturating_add_signed(-(n as i64));
        }
        let sr = ui.interact(sb, ui.id().with("sb"), Sense::click_and_drag());
        if let (true, Some(p)) = (sr.dragged() || sr.clicked(), sr.interact_pointer_pos()) {
            // f64: kéo thumb chỉ cần chính xác tương đối, vị trí chính xác đã có Go to
            self.top = (((p.y - sb.top()) / sb.height()).clamp(0.0, 1.0) as f64 * maxtop as f64) as u64;
        }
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
                let u = p.x - hx;
                let uh = if u >= 24.0 * cw + gap { u - gap } else { u.min(24.0 * cw - 0.01) };
                let col = (if p.x >= ax { (p.x - ax) / cw } else { uh / (3.0 * cw) }).clamp(0.0, 15.0) as u64;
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
                    let i = (dr * 16 + col).min(self.maxsel());
                    self.sel = i;
                    if press {
                        if !ui.input(|i| i.modifiers.shift) {
                            self.anc = i; // Shift+click giữ nguyên neo để mở rộng vùng chọn
                        }
                        self.ascii = p.x >= ax;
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
                let pg = 16 * rows as i64;
                for (k, v) in [
                    (Key::ArrowLeft, -1i64),
                    (Key::ArrowRight, 1),
                    (Key::ArrowUp, -16),
                    (Key::ArrowDown, 16),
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
            if ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Copy))) {
                ui.ctx().copy_text(self.copy());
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
            self.top = (self.sel / 16).saturating_sub(rows / 2);
        }
        if follow {
            let sr = self.sel / 16;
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

        let sl = slots(self.top, rows, total, rps);
        let start = self.top * 16;
        let want = (sl.iter().filter(|s| !s.0).count() as u64 * 16).min(self.len.saturating_sub(start)) as usize;
        let (buf, fl, e) = self.chunk2(start, want, true);
        let got = want;
        self.err = e;

        // encoding nhiều byte: giải mã cả cửa sổ, đọc lùi/tiến vài byte để ký tự bị cắt ngang hàng vẫn đúng
        let pre = start.min(4) as usize;
        let cells = (1..=3).contains(&self.enc).then(|| decode(&self.bytes(start - pre as u64, pre + want + 4), self.enc));
        let p = ui.painter_at(gr);
        let (lo, hi) = (self.sel.min(self.anc), self.sel.max(self.anc));
        let v = ui.visuals();
        let (fg, selbg) = (v.text_color(), v.selection.bg_fill);
        let (hl, selc) = (v.selection.stroke.color, (self.sel % 16) as usize);
        p.rect_filled(Rect::from_min_size(avail.min, Vec2::new(gr.width(), RH)), 0.0, bar);
        p.hline(avail.left()..=gr.right(), avail.top() + RH, egui::Stroke::new(1.0_f32, bd));
        p.text(pos2(gx, avail.top()), Align2::LEFT_TOP, &FMT[self.fmt].0[..3], font.clone(), hd);
        let (eh, ename) = (ui.id().with("enc"), format!("Text · {} ▾", ENC[self.enc].1));
        let er = ui.interact(
            Rect::from_min_size(pos2(ax, avail.top()), Vec2::new((ename.chars().count() as f32 + 1.0) * cw, RH)),
            eh,
            Sense::click(),
        );
        p.text(pos2(ax, avail.top()), Align2::LEFT_TOP, ename, font.clone(), hd);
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
        p.vline(hx + 23.5 * cw + gap / 2.0, avail.top() + 2.0..=avail.top() + RH - 2.0, egui::Stroke::new(1.0_f32, line));
        for c in 0..16usize {
            let x = cx(c);
            if c == selc {
                p.rect_filled(Rect::from_min_size(pos2(x - cw * 0.25, avail.top()), Vec2::new(2.5 * cw, RH)), 3.0, selbg);
            }
            p.text(pos2(x, avail.top()), Align2::LEFT_TOP, format!("{c:02X}"), font.clone(), if c == selc { hl } else { hd });
        }
        for (si, &(band, dr)) in sl.iter().enumerate() {
            let y = avail.top() + (si + 1) as f32 * RH;
            if band {
                let ss = self.ss;
                p.rect_filled(Rect::from_min_size(pos2(avail.left(), y), Vec2::new(gr.width(), RH)), 0.0, bar);
                p.hline(avail.left()..=gr.right(), y, egui::Stroke::new(1.0_f32, hd.gamma_multiply(0.6)));
                let t = format!("Sector {dr}  ·  {}{}  ·  {ss} bytes", FMT[self.fmt].2, off(dr * ss, self.fmt, dw));
                p.text(pos2(gx, y + RH / 2.0), Align2::LEFT_CENTER, t, FontId::proportional(13.0), hd);
                continue;
            }
            let o = dr * 16;
            if o >= self.len + self.untitled as u64 {
                break;
            }
            let lx = hx + 23.5 * cw + gap / 2.0;
            p.vline(lx, y + 2.0..=y + RH - 2.0, egui::Stroke::new(1.0_f32, line));
            let cur = self.sel / 16 == dr;
            if cur {
                p.rect_filled(Rect::from_min_size(pos2(gx - 4.0, y), Vec2::new(dw as f32 * cw + 8.0, RH)), 3.0, selbg.gamma_multiply(0.55));
            }
            p.text(pos2(gx, y), Align2::LEFT_TOP, off(o, self.fmt, dw), font.clone(), if cur { hl } else { off_c });
            let (mut asc, mut ax0) = (String::with_capacity(16), ax);
            for c in 0..16u64 {
                let i = o + c;
                if i > self.len || (i == self.len && !(self.untitled && i == self.sel)) {
                    break;
                }
                let k = ((dr - self.top) * 16 + c) as usize;
                let b = (k < got).then(|| buf[k]);
                let (hxp, axp) = (cx(c as usize), ax + c as f32 * cw);
                if (lo..=hi).contains(&i) {
                    let w = (if i == hi || c == 15 { 2.5 } else { 3.0 }) * cw + if c == 7 && i != hi { gap } else { 0.0 }; // nối liền các ô trong vùng chọn
                    let bg = if i == self.sel { selbg } else { selbg.gamma_multiply(0.55) };
                    p.rect_filled(Rect::from_min_size(pos2(hxp - cw * 0.25, y), Vec2::new(w, RH)), 0.0, bg);
                    p.rect_filled(Rect::from_min_size(pos2(axp, y), Vec2::new(cw, RH)), 0.0, bg);
                }
                if i == self.sel {
                    // viền sáng ở cột đang nhập, mờ hơn ở cột còn lại
                    let (hc, ac) = if self.ascii { (hl.gamma_multiply(0.35), hl) } else { (hl, hl.gamma_multiply(0.35)) };
                    let rc = Rect::from_min_size(pos2(hxp - cw * 0.25, y), Vec2::new(2.5 * cw, RH));
                    p.rect_stroke(rc, 0.0, egui::Stroke::new(1.0_f32, hc), egui::StrokeKind::Inside);
                    let ra = Rect::from_min_size(pos2(axp, y), Vec2::new(cw, RH));
                    p.rect_stroke(ra, 0.0, egui::Stroke::new(1.0_f32, ac), egui::StrokeKind::Inside);
                }
                let txt = match (i == self.sel, self.nib, b) {
                    (true, Some(h), _) => format!("{h:X}_"),
                    _ if i >= self.len => String::new(),
                    (_, _, Some(b)) => format!("{b:02X}"),
                    _ => "??".into(),
                };
                let col = if fl.get(k).copied().unwrap_or(false) {
                    Color32::ORANGE
                } else if b == Some(0) {
                    dim
                } else {
                    fg
                };
                p.text(pos2(hxp, y), Align2::LEFT_TOP, txt, font.clone(), col);
                let ch = if i >= self.len {
                    ' '
                } else if let Some(cs) = &cells {
                    cs.get(pre + (i - start) as usize).copied().unwrap_or('.')
                } else {
                    b.map_or('?', |b| sbyte(b, self.enc))
                };
                if (ch as u32) < 0x100 {
                    if asc.is_empty() {
                        ax0 = axp;
                    }
                    asc.push(ch);
                } else {
                    // glyph ngoài Latin-1 có thể rộng khác ô: vẽ riêng từng ô để không lệch cột
                    if !asc.is_empty() {
                        p.text(pos2(ax0, y), Align2::LEFT_TOP, std::mem::take(&mut asc), font.clone(), fg);
                    }
                    p.text(pos2(axp, y), Align2::LEFT_TOP, ch, font.clone(), fg);
                }
            }
            if !asc.is_empty() {
                p.text(pos2(ax0, y), Align2::LEFT_TOP, asc, font.clone(), fg);
            }
        }

        let th = 24.0;
        let ty = sb.top() + (self.top as f64 / maxtop.max(1) as f64) as f32 * (sb.height() - th);
        let vis = ui.visuals();
        ui.painter().rect_filled(sb, 0.0, vis.extreme_bg_color);
        ui.painter().rect_filled(
            Rect::from_min_size(pos2(sb.left() + 2.0, ty), Vec2::new(sbw - 4.0, th)),
            3.0,
            vis.widgets.inactive.bg_fill,
        );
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
