use std::{path::PathBuf};
use crate::model::{Cmp, FindDlg, Tab};

#[derive(Default)]
pub(crate) struct App {
    pub(crate) tabs: Vec<Tab>,
    pub(crate) cur: usize,
    pub(crate) fmt: usize, // dùng chung cho mọi tab
    pub(crate) enc: usize, // encoding cột text, dùng chung cho mọi tab
    pub(crate) err: Option<String>,
    pub(crate) closing: Option<usize>, // tab đang hỏi lưu trước khi đóng
    pub(crate) quit_ask: bool, // hỏi lưu trước khi thoát chương trình
    pub(crate) force: bool,    // đã xác nhận thoát, không chặn nữa
    pub(crate) newn: u32,      // đếm số tab NewFile đã tạo
    pub(crate) find: FindDlg,
    pub(crate) be: bool,        // Data inspector: big endian
    pub(crate) hide_insp: bool, // ẩn Data inspector
    pub(crate) bpr: usize,  // byte mỗi hàng, 1..=64, dùng chung cho mọi tab
    pub(crate) cols: usize, // 0 Hex + Text, 1 Hex only, 2 Text only
    pub(crate) bpr_dlg: Option<String>, // hộp thoại Custom bytes per row
    pub(crate) ent: usize,  // thanh entropy: 0 Off, 1 Slim, 2 Graph
    pub(crate) theme: usize,    // 0 System, 1 Light, 2 Dark
    pub(crate) disk: Option<crate::ui::disk::DiskDlg>, // hộp thoại chọn ổ/phân vùng
    pub(crate) sec: Option<crate::ui::disk::SecDlg>,   // hộp thoại chọn sector size
    pub(crate) cmps: Vec<Cmp>,                         // các tab so sánh hai file
    pub(crate) cmp_on: Option<usize>,                  // tab so sánh đang xem (None = đang xem tab file)
    pub(crate) cmp_dlg: Option<crate::ui::compare::CmpDlg>, // hộp thoại Compare files
}

impl App {
    pub(crate) fn add(&mut self, p: PathBuf) {
        let p = std::fs::canonicalize(&p).unwrap_or(p); // một file chỉ mở một tab
        if let Some(i) = self.tabs.iter().position(|t| t.path == p) {
            self.cur = i;
            self.cmp_on = None;
            return;
        }
        match Tab::open(p) {
            Ok(t) => {
                self.err = None;
                self.tabs.push(t);
                self.cur = self.tabs.len() - 1;
                self.cmp_on = None;
            }
            Err(e) => self.err = Some(e),
        }
    }

    pub(crate) fn new_tab(&mut self) {
        self.newn += 1;
        let name = if self.newn == 1 { "NewFile".to_string() } else { format!("NewFile {}", self.newn) };
        let mut t = Tab::blank(name);
        (t.fmt, t.enc) = (self.fmt, self.enc);
        self.tabs.push(t);
        self.cur = self.tabs.len() - 1;
        self.cmp_on = None;
    }

    // Save As: ghi ra file mới rồi chuyển tab sang file đó. Trả về true nếu thành công.
    pub(crate) fn save_as(&mut self, i: usize) -> bool {
        let t = &self.tabs[i];
        let init = if t.untitled { "NewFile.bin".to_string() } else { t.name.clone() };
        let Some(p) = rfd::FileDialog::new().set_file_name(init).save_file() else { return false };
        if let Ok(c) = std::fs::canonicalize(&p) {
            if self.tabs[i].path == c {
                self.tabs[i].save();
                return !self.tabs[i].dirty();
            }
            if self.tabs.iter().any(|t| t.path == c) {
                self.err = Some(format!("{}: already open in another tab", p.display()));
                return false;
            }
        }
        if let Err(e) = self.tabs[i].write_to(&p) {
            self.err = Some(format!("{}: {e}", p.display()));
            return false;
        }
        match Tab::open(std::fs::canonicalize(&p).unwrap_or(p)) {
            Ok(mut n) => {
                let o = &mut self.tabs[i];
                n.sel = o.sel.min(n.len.saturating_sub(1));
                n.anc = n.sel;
                n.top = o.top;
                n.bpr = o.bpr;
                (n.fmt, n.enc) = (o.fmt, o.enc);
                n.finds = std::mem::take(&mut o.finds);
                n.fcur = o.fcur;
                self.tabs[i] = n;
                self.err = None;
                true
            }
            Err(e) => {
                self.err = Some(e);
                false
            }
        }
    }

    // Find Next / Find Previous (rev đảo hướng) hoặc Find All
    pub(crate) fn find_cmd(&mut self, all: bool, rev: bool) {
        let up = self.find.up ^ rev;
        let (pat, label) = match self.find.pattern(self.enc) {
            Ok(x) => x,
            Err(e) => {
                self.find.msg = Some((e, true));
                return;
            }
        };
        let Some(t) = self.tabs.get_mut(self.cur) else {
            self.find.msg = Some(("No file open".into(), true));
            return;
        };
        if all {
            t.find_all(pat, label);
            self.find.msg = None;
            return;
        }
        self.find.msg = match t.find_step(&pat, up) {
            Some(false) => None,
            Some(true) => Some(("Wrapped around".into(), false)),
            None => Some(("Not found".into(), true)),
        };
    }

    pub(crate) fn save_all(&mut self) -> bool {
        for i in 0..self.tabs.len() {
            if !self.tabs[i].dirty() {
                continue;
            }
            if self.tabs[i].untitled {
                if !self.save_as(i) {
                    return false;
                }
            } else {
                self.tabs[i].save();
                if !!self.tabs[i].dirty() {
                    return false;
                }
            }
        }
        true
    }

    pub(crate) fn close(&mut self, i: usize) {
        self.tabs.remove(i);
        // tab so sánh dùng file vừa đóng thì bỏ; chỉ số các tab phía sau lùi một
        let old_on = self.cmp_on;
        let mut keep = Vec::with_capacity(self.cmps.len());
        let mut on = None;
        for (n, mut c) in std::mem::take(&mut self.cmps).into_iter().enumerate() {
            if c.ia == i || c.ib == i {
                continue;
            }
            if c.ia > i {
                c.ia -= 1;
            }
            if c.ib > i {
                c.ib -= 1;
            }
            if old_on == Some(n) {
                on = Some(keep.len());
            }
            keep.push(c);
        }
        self.cmps = keep;
        self.cmp_on = on;
        if i < self.cur {
            self.cur -= 1;
        }
        self.cur = self.cur.min(self.tabs.len().saturating_sub(1));
    }

    pub(crate) fn req_close(&mut self, i: usize) {
        if !self.tabs[i].dirty() {
            self.close(i);
        } else {
            self.closing = Some(i);
        }
    }
}
