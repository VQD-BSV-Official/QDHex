use std::{cell::RefCell, collections::BTreeMap, fs::{File, OpenOptions}, io, path::{Path, PathBuf}};
use crate::util::{FMT, dec_text, off, rd, wr};
use crate::ui::dialogs::select_block::Blk;
use super::{Dels, Op, Seg, Src, FindRes};

// lần copy gần nhất ở cột text: (text đã đưa ra clipboard, encoding, byte gốc)
thread_local!(static CLIP: RefCell<(String, usize, Vec<u8>)> = Default::default());

// byte gốc nếu clipboard hệ thống vẫn là nội dung app vừa copy (egui đổi CRLF thành LF khi dán)
pub(crate) fn raw_clip(s: &str, enc: usize) -> Option<Vec<u8>> {
    let lf = |s: &str| s.replace("\r\n", "\n");
    CLIP.with_borrow(|c| (c.1 == enc && !c.2.is_empty() && lf(&c.0) == lf(s)).then(|| c.2.clone()))
}

#[derive(Default)]
pub(crate) struct Tab {
    pub(crate) path: PathBuf,
    pub(crate) f: Option<File>,
    pub(crate) name: String,
    pub(crate) len: u64,
    pub(crate) rw: bool,
    pub(crate) untitled: bool, // tab mới tạo trong bộ nhớ, chưa có file trên đĩa
    pub(crate) top: u64, // dòng đầu tiên đang hiển thị; u64 vì f32 không đủ chính xác cho file lớn
    pub(crate) sel: u64,
    pub(crate) anc: u64, // đầu còn lại của vùng bôi đen
    pub(crate) fmt: usize,
    pub(crate) enc: usize, // encoding cột text, chỉ số trong ENC
    pub(crate) blk: Option<Blk>,
    pub(crate) acc: f32,
    pub(crate) bpr: u64,  // số byte mỗi hàng ở lần vẽ gần nhất; `top` tính theo giá trị này
    pub(crate) xoff: f32, // cuộn ngang của lưới hex
    pub(crate) vis_rows: u64, // số hàng đang hiển thị, cho khung trên thanh entropy
    pub(crate) ent: crate::ui::entropy::Entropy,
    pub(crate) edit: BTreeMap<u64, u8>, // overlay ghi đè, khóa là offset vật lý
    pub(crate) dels: Dels,
    pub(crate) ins: BTreeMap<u64, Vec<u8>>, // khối byte chèn thêm: khóa là offset vật lý, khối nằm ngay trước byte đó
    pub(crate) lay: Vec<Seg>, // bản đồ nội dung ảo, dựng lại bằng relay()
    pub(crate) plen: u64, // độ dài vật lý; len = plen - đã xóa
    pub(crate) base: u64, // offset đầu trong file/thiết bị (phân vùng nằm trong ổ)
    pub(crate) al: u64,   // thiết bị thô: đọc phải căn theo sector của thiết bị
    pub(crate) ss: u64,   // sector size dùng để chia hàng ngang; 0 = không chia
    pub(crate) dev: bool, // ổ vật lý (đọc thô)
    pub(crate) info: Option<String>,
    pub(crate) undo: Vec<(Op, bool)>, // (thao tác hoàn tác, gộp với mục bên dưới)
    pub(crate) redo: Vec<(Op, bool)>,
    pub(crate) ascii: bool, // đang nhập ở cột ASCII
    pub(crate) reveal: bool, // yêu cầu cuộn để thấy dòng đang chọn
    pub(crate) note: Option<String>,
    pub(crate) finds: Vec<FindRes>,
    pub(crate) fcur: usize,
    pub(crate) marks: Vec<(u64, u64)>, // bookmark [a, b], xếp theo a
    pub(crate) last_hit: Option<u64>,
    pub(crate) nib: Option<u32>,
    pub(crate) goto: Option<String>,
    pub(crate) goto_err: bool,
    pub(crate) center: bool, // yêu cầu đưa dòng đang chọn ra giữa màn hình
    pub(crate) err: Option<String>,
}

impl Tab {
    pub(crate) fn open(p: PathBuf) -> Result<Tab, String> {
        let (f, rw) = match OpenOptions::new().read(true).write(true).open(&p) {
            Ok(f) => (f, true),
            Err(_) => (File::open(&p).map_err(|e| format!("{}: {e}", p.display()))?, false),
        };
        let len = f.metadata().map_or(0, |m| m.len());
        let mut t = Tab {
            len,
            plen: len,
            name: p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
            f: Some(f),
            rw,
            path: p,
            ..Default::default()
        };
        t.relay();
        Ok(t)
    }
    // đọc tại offset p của nguồn; ổ thô chỉ cho đọc theo bội số sector nên đọc cả đoạn đã căn rồi cắt lại
    fn rdat(&self, f: &File, b: &mut [u8], p: u64) -> io::Result<usize> {
        let o = p + self.base;
        if !self.dev {
            return rd(f, b, o);
        }
        let a = self.al.max(512);
        let s = o / a * a;
        let mut t = vec![0u8; ((o + b.len() as u64).div_ceil(a) * a - s) as usize];
        let mut got = 0;
        while got < t.len() {
            match rd(f, &mut t[got..], s + got as u64)? {
                0 => break,
                k => got += k,
            }
        }
        let i = (o - s) as usize;
        let n = got.saturating_sub(i).min(b.len());
        b[..n].copy_from_slice(&t[i..i + n]);
        Ok(n)
    }
    // nội dung ảo (file trừ phần đã xóa, cộng overlay) của [c, c+n); phần vượt quá len là 0
    pub(crate) fn chunk(&self, c: u64, n: usize) -> Vec<u8> {
        self.chunk2(c, n, false).0
    }
    // thêm: cờ "byte đã sửa/chèn" (nếu m) và lỗi đọc đầu tiên
    pub(crate) fn chunk2(&self, c: u64, n: usize, m: bool) -> (Vec<u8>, Vec<bool>, Option<String>) {
        let (mut b, mut fl, mut err) = (vec![0u8; n], vec![false; if m { n } else { 0 }], None);
        let end = c.saturating_add(n as u64).min(self.len);
        let mut i = self.lay.partition_point(|g| g.v + g.n <= c);
        while c < end && i < self.lay.len() && self.lay[i].v < end {
            let g = &self.lay[i];
            let (a, z) = (c.max(g.v), end.min(g.v + g.n));
            let (bo, l, so) = ((a - c) as usize, (z - a) as usize, a - g.v);
            match g.s {
                Src::Orig(p0) => {
                    let p = p0 + so;
                    if let Some(f) = &self.f {
                        let mut got = 0;
                        while got < l {
                            match self.rdat(f, &mut b[bo + got..bo + l], p + got as u64) {
                                Ok(0) => break,
                                Ok(k) => got += k,
                                Err(e) => {
                                    err = Some(e.to_string());
                                    break;
                                }
                            }
                        }
                    }
                    for (&o, &v) in self.edit.range(p..p + l as u64) {
                        b[bo + (o - p) as usize] = v;
                        if m {
                            fl[bo + (o - p) as usize] = true;
                        }
                    }
                }
                Src::Ins(an, o0) => {
                    if let Some(sl) = self.ins.get(&an).and_then(|k| k.get(o0 + so as usize..o0 + so as usize + l)) {
                        b[bo..bo + l].copy_from_slice(sl);
                    }
                    if m {
                        fl[bo..bo + l].fill(true);
                    }
                }
            }
            i += 1;
        }
        (b, fl, err)
    }
    pub(crate) fn bytes(&self, o: u64, n: usize) -> Vec<u8> {
        self.chunk(o, n.min(self.len.saturating_sub(o) as usize))
    }
    pub(crate) fn blank(name: String) -> Tab {
        Tab { name, rw: true, untitled: true, ..Default::default() }
    }
    pub(crate) fn select_all(&mut self) {
        if self.len > 0 {
            (self.anc, self.sel, self.nib) = (0, self.maxsel(), None);
        }
    }
    // offset lớn nhất có thể chọn; tab mới cho phép đặt con trỏ ở cuối để gõ nối thêm
    pub(crate) fn maxsel(&self) -> u64 {
        if self.untitled { self.len } else { self.len.saturating_sub(1) }
    }
    pub(crate) fn byte(&self, o: u64) -> Option<u8> {
        (o < self.len).then(|| self.chunk(o, 1)[0])
    }
    // độ dài đã đổi thì không ghi tại chỗ được, phải chép lại cả file (Job)
    pub(crate) fn needs_rewrite(&self) -> bool {
        !self.dels.r.is_empty() || !self.ins.is_empty()
    }
    // ghi đè tại chỗ; chỉ dùng khi !needs_rewrite()
    pub(crate) fn save(&mut self) {
        let Some(f) = &self.f else { return };
        // gộp các byte liền nhau thành một lần ghi
        let mut runs: Vec<(u64, Vec<u8>)> = vec![];
        for (&o, &v) in &self.edit {
            match runs.last_mut() {
                Some((s, r)) if *s + r.len() as u64 == o => r.push(v),
                _ => runs.push((o, vec![v])),
            }
        }
        match runs.iter().try_for_each(|(s, r)| wr(f, r, *s)) {
            Ok(()) => {
                self.edit.clear();
                self.undo.clear();
                self.redo.clear();
            }
            Err(e) => self.err = Some(e.to_string()),
        }
    }
    // tmp chứa nội dung mới: đổi tên file gốc thành .bak, đưa tmp vào chỗ cũ rồi mở lại
    pub(crate) fn commit_save(&mut self, tmp: &Path) -> Result<(), String> {
        let mk = |s: &str| {
            let mut o = self.path.as_os_str().to_owned();
            o.push(s);
            PathBuf::from(o)
        };
        let (mut bak, mut n) = (mk(".bak"), 0);
        while bak.exists() {
            n += 1;
            bak = mk(&format!(".bak{n}")); // không ghi đè bản backup cũ
        }
        let fail = |e: io::Error| format!("Save failed: {e}");
        let _ = std::fs::metadata(&self.path).and_then(|m| std::fs::set_permissions(tmp, m.permissions()));
        std::fs::rename(&self.path, &bak).map_err(fail)?;
        if let Err(e) = std::fs::rename(tmp, &self.path) {
            let _ = std::fs::rename(&bak, &self.path);
            return Err(fail(e));
        }
        let (f, rw) = match OpenOptions::new().read(true).write(true).open(&self.path) {
            Ok(f) => (f, true),
            Err(_) => match File::open(&self.path) {
                Ok(f) => (f, false),
                Err(e) => return Err(format!("Saved, but reopen failed: {e}")),
            },
        };
        self.len = f.metadata().map_or(0, |m| m.len());
        (self.f, self.rw, self.plen, self.dels) = (Some(f), rw, self.len, Dels::default());
        self.ins.clear();
        self.relen();
        self.edit.clear();
        self.undo.clear();
        self.redo.clear();
        self.stale();
        (self.nib, self.sel, self.anc) = (None, self.sel.min(self.maxsel()), self.anc.min(self.maxsel()));
        self.info = bak.file_name().map(|n| format!("Backup: {}", n.to_string_lossy()));
        Ok(())
    }
    pub(crate) fn copy(&mut self) -> String {
        if self.len == 0 {
            return String::new();
        }
        let (lo, hi) = (self.sel.min(self.anc), self.sel.max(self.anc).min(self.len - 1));
        if lo > hi {
            return String::new();
        }
        if hi - lo >= 1 << 20 {
            self.note = Some("Copied only the first 1 MiB of the selection".into());
        }
        let b = self.chunk(lo, (hi - lo + 1).min(1 << 20) as usize);
        if self.ascii {
            // clipboard Windows cắt chuỗi tại NUL
            let s = dec_text(&b, self.enc).replace('\0', "\u{2400}");
            CLIP.set((s.clone(), self.enc, b));
            return s;
        }
        b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
    }
    // Cut (Ctrl+X): trả về nội dung để đưa vào clipboard rồi xóa; None = không cắt gì
    pub(crate) fn cut(&mut self) -> Option<String> {
        if !self.rw {
            self.note = Some("Can't cut: read only".into());
            return None;
        }
        let (lo, hi) = (self.sel.min(self.anc), self.sel.max(self.anc));
        if lo >= self.len {
            return None;
        }
        // copy() chỉ lấy 1 MiB đầu nên không được xóa nhiều hơn thế
        if hi - lo >= 1 << 20 {
            self.note = Some("Can't cut more than 1 MiB".into());
            return None;
        }
        self.note = None;
        let s = self.copy();
        self.delete(false);
        Some(s)
    }
    // Copy Offset: offset đầu vùng chọn theo "Offset format", dán được vào Go to
    pub(crate) fn offset_text(&self) -> String {
        format!("{}{}", FMT[self.fmt].2, off(self.sel.min(self.anc), self.fmt, 1))
    }
    pub(crate) fn jump(&mut self, s: &str) -> bool {
        let s = s.trim().replace('_', "").to_lowercase();
        let (sign, s) = match s.as_bytes().first() {
            Some(b'+') => (1, &s[1..]),
            Some(b'-') => (-1, &s[1..]),
            _ => (0, &s[..]),
        };
        let (d, r) = match s.get(..2) {
            Some("0x") => (&s[2..], 16),
            Some("0o") => (&s[2..], 8),
            _ => (s, FMT[self.fmt].1),
        };
        let Ok(v) = u64::from_str_radix(d, r) else { return false };
        let v = match sign {
            1 => self.sel.saturating_add(v),
            -1 => self.sel.saturating_sub(v),
            _ => v,
        };
        self.sel = v.min(self.maxsel());
        self.anc = self.sel;
        self.nib = None;
        self.center = true;
        true
    }
}
