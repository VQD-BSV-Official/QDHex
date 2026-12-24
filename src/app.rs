use std::{path::PathBuf};
use crate::model::{Cmp, FindDlg, Job, JobKind, Recent, Tab};

// việc làm tiếp khi Job lưu xong
pub(crate) enum After {
    Close,
    Quit,
}

#[derive(Default)]
pub(crate) struct App {
    pub(crate) job: Option<Job>,
    pub(crate) job_stop: bool,
    pub(crate) job_x: Option<eframe::egui::Rect>, // vùng nút huỷ
    pub(crate) after: Option<After>,
    pub(crate) exp: Option<crate::ui::dialogs::export::ExpDlg>,
    pub(crate) tabs: Vec<Tab>,
    pub(crate) recent: Recent, // file đã mở gần đây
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
    pub(crate) about: bool, // hộp thoại About
    pub(crate) hide_ent: bool, // ẩn thanh entropy (Slim + Graph)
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
            self.recent.touch(&self.tabs[i].path);
            return;
        }
        match Tab::open(p) {
            Ok(mut t) => {
                let off = self.recent.touch(&t.path);
                if off > 0 {
                    t.sel = off.min(t.maxsel());
                    t.anc = t.sel;
                    t.center = true;
                }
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

    // true = đã lưu xong ngay; false = huỷ, lỗi hoặc đang chạy Job
    pub(crate) fn save_tab(&mut self, i: usize) -> bool {
        let t = &mut self.tabs[i];
        if t.untitled {
            return self.save_as(i);
        }
        if !t.needs_rewrite() {
            t.save();
            return !t.dirty();
        }
        let j = Job::new(t, JobKind::Save, t.path.clone(), 0, t.len, false, false);
        self.start(j);
        false
    }

    fn start(&mut self, j: std::io::Result<Job>) {
        match j {
            Ok(j) => self.job = Some(j),
            Err(e) => self.err = Some(format!("Save failed: {e}")),
        }
    }

    // Save As: ghi ra file mới bằng Job, xong thì reopen_as chuyển tab sang file đó
    pub(crate) fn save_as(&mut self, i: usize) -> bool {
        let t = &self.tabs[i];
        let init = if t.untitled { "NewFile.bin".to_string() } else { t.name.clone() };
        let Some(p) = rfd::FileDialog::new().set_file_name(init).save_file() else { return false };
        if let Ok(c) = std::fs::canonicalize(&p) {
            if self.tabs[i].path == c {
                return self.save_tab(i);
            }
            if self.tabs.iter().any(|t| t.path == c) {
                self.err = Some(format!("{}: already open in another tab", p.display()));
                return false;
            }
        }
        let t = &self.tabs[i];
        let j = Job::new(t, JobKind::SaveAs, p, 0, t.len, false, false);
        self.start(j);
        false
    }

    pub(crate) fn reopen_as(&mut self, i: usize, p: PathBuf) -> Result<(), String> {
        let mut n = Tab::open(std::fs::canonicalize(&p).unwrap_or(p))?;
        self.recent.touch(&n.path);
        let o = &mut self.tabs[i];
        n.sel = o.sel.min(n.len.saturating_sub(1));
        n.anc = n.sel;
        n.top = o.top;
        n.bpr = o.bpr;
        (n.fmt, n.enc) = (o.fmt, o.enc);
        n.finds = std::mem::take(&mut o.finds);
        n.fcur = o.fcur;
        self.tabs[i] = n;
        Ok(())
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
        (0..self.tabs.len()).all(|i| !self.tabs[i].dirty() || self.save_tab(i))
    }

    // nhớ vị trí con trỏ; bỏ qua tab mới, ổ đĩa và disk image
    pub(crate) fn remember(&mut self, i: usize) {
        if let Some(t) = self.tabs.get(i).filter(|t| !t.untitled && !t.dev && t.ss == 0) {
            self.recent.set_off(&t.path, t.sel);
        }
    }

    pub(crate) fn close(&mut self, i: usize) {
        self.remember(i);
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
