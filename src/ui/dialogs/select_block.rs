// hộp thoại Select block: 3 ô Start / End / Length liên động + radio Hex / Dec / Oct
use eframe::egui::{self, Color32, Key};

pub(crate) struct Blk {
    pub(crate) start: String,
    pub(crate) end: String,
    pub(crate) len: String,
    pub(crate) base: u32, // 16, 10 hoặc 8: hệ dùng để hiển thị và để đọc số không có tiền tố
    pub(crate) focus: bool,
}

// hệ do radio quyết định; chỉ chấp nhận tiền tố trùng hệ (0x cho Hex, 0o cho Oct), tiền tố khác = sai
fn parse(base: u32, s: &str) -> Option<u64> {
    let t = s.trim().replace('_', "").to_lowercase();
    let d = match base {
        16 => t.strip_prefix("0x"),
        8 => t.strip_prefix("0o"),
        _ => None,
    }
    .unwrap_or(&t);
    if d.starts_with('+') {
        return None; // from_str_radix nhận '+'
    }
    u64::from_str_radix(d, base).ok()
}

fn fmt(base: u32, n: u64) -> String {
    match base {
        16 => format!("0x{n:X}"),
        8 => format!("0o{n:o}"),
        _ => n.to_string(),
    }
}

impl Blk {
    // lo..=hi là vùng đang bôi đen
    pub(crate) fn new(lo: u64, hi: u64) -> Self {
        let mut b = Blk { start: String::new(), end: String::new(), len: String::new(), base: 16, focus: true };
        b.start = fmt(16, lo);
        b.end = fmt(16, hi);
        b.len = fmt(16, hi - lo + 1);
        b
    }

    fn p(&self, s: &str) -> Option<u64> {
        parse(self.base, s)
    }

    // (đầu, cuối) bao gồm cả hai đầu
    pub(crate) fn range(&self, mx: u64) -> Result<(u64, u64), String> {
        let s = self.p(&self.start).ok_or("Invalid start offset")?;
        let e = self.p(&self.end).ok_or("Invalid end offset")?;
        let l = self.p(&self.len).ok_or("Invalid length")?;
        if l == 0 {
            return Err("Length must be at least 1".into());
        }
        if e < s {
            return Err("End is before start".into());
        }
        if e - s + 1 != l {
            return Err("Length doesn't match the range".into());
        }
        if e > mx {
            return Err(format!("Beyond end of file (last offset 0x{mx:X})"));
        }
        Ok((s, e))
    }

    // đổi Length -> tính lại End (Start cố định)
    fn from_len(&mut self) {
        if let (Some(s), Some(l)) = (self.p(&self.start), self.p(&self.len)) {
            if let Some(e) = l.checked_sub(1).and_then(|l| s.checked_add(l)) {
                self.end = fmt(self.base, e);
            }
        }
    }

    // đổi Start hoặc End -> điểm còn lại cố định, tính lại Length; giá trị chưa hợp lệ thì không đụng ô khác
    fn from_end(&mut self) {
        if let (Some(s), Some(e)) = (self.p(&self.start), self.p(&self.end)) {
            if e >= s {
                self.len = fmt(self.base, e - s + 1);
            }
        }
    }

    // đổi hệ: viết lại cả 3 ô theo hệ mới (ô nào đang sai thì giữ nguyên chữ)
    fn rebase(&mut self, old: u32) {
        let nb = self.base;
        for s in [&mut self.start, &mut self.end, &mut self.len] {
            if let Some(n) = parse(old, s) {
                *s = fmt(nb, n);
            }
        }
    }
}

// vẽ hộp thoại; trả về (còn mở, bấm Select / Enter)
pub(crate) fn show(ctx: &egui::Context, b: &mut Blk, mx: u64) -> (bool, bool) {
    let (mut keep, mut ok, mut cancel) = (true, false, false);
    egui::Window::new("Select block").open(&mut keep).collapsible(false).resizable(false).show(ctx, |ui| {
        ui.set_width(280.0);
        let mut lost = false;
        let field = |ui: &mut egui::Ui, label: &str, text: &mut String| {
            ui.weak(label);
            let r = ui.add(egui::TextEdit::singleline(text).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
            ui.add_space(4.0);
            r
        };
        let r1 = field(ui, "Start offset", &mut b.start);
        if std::mem::take(&mut b.focus) {
            r1.request_focus();
        }
        let r2 = field(ui, "End offset", &mut b.end);
        let r3 = field(ui, "Length (bytes)", &mut b.len);
        if r3.changed() {
            b.from_len();
        } else if r1.changed() || r2.changed() {
            b.from_end();
        }
        lost |= r1.lost_focus() || r2.lost_focus() || r3.lost_focus();

        let old = b.base;
        ui.horizontal(|ui| {
            ui.weak("Format");
            ui.radio_value(&mut b.base, 16, "Hex");
            ui.radio_value(&mut b.base, 10, "Dec");
            ui.radio_value(&mut b.base, 8, "Oct");
        });
        if b.base != old {
            b.rebase(old);
        }

        match b.range(mx) {
            Ok((s, e)) => ui.weak(format!("→ {} – {} · {} bytes", fmt(b.base, s), fmt(b.base, e), e - s + 1)),
            Err(m) => ui.colored_label(Color32::LIGHT_RED, m),
        };
        ok = lost && ui.input(|i| i.key_pressed(Key::Enter));
        ui.horizontal(|ui| {
            ok |= ui.button("Select").clicked();
            cancel = ui.button("Cancel").clicked();
        });
    });
    (keep && !cancel, ok)
}
