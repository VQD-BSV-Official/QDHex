use std::{collections::BTreeMap, fs::{File, OpenOptions}, io::{self, Write}, path::{Path, PathBuf}};
use crate::util::{CAP, CH, ENC, FMT, enc_str, parse_hex, parse_hex_w, pnum, rd, wr};

// mẫu tìm kiếm: m[i] = 0xFF byte cố định, 0 = ?? ; a = vị trí byte cố định đầu tiên
pub(crate) struct Pat {
    pub(crate) b: Vec<u8>,
    pub(crate) m: Vec<u8>,
    pub(crate) ci: bool, // không phân biệt hoa/thường (b đã hạ về chữ thường)
    pub(crate) a: usize,
}

impl Pat {
    pub(crate) fn new(b: Vec<u8>, m: Vec<u8>, ci: bool) -> Option<Pat> {
        let a = m.iter().position(|&x| x != 0)?;
        Some(Pat { b, m, ci, a })
    }
    pub(crate) fn eq(&self, s: &[u8]) -> bool {
        s.iter().zip(&self.b).zip(&self.m).all(|((x, p), m)| x & m == *p)
    }
}

// một lần Find All = một tab kết quả ở dưới
pub(crate) struct FindRes {
    pub(crate) label: String,
    pub(crate) pat: Pat,
    pub(crate) hits: Vec<u64>,
    pub(crate) pos: u64, // đã quét tới đâu
    pub(crate) done: bool,
    pub(crate) capped: bool,
    pub(crate) sel: usize,
}

pub(crate) struct FindDlg {
    pub(crate) open: bool,
    pub(crate) focus: bool,
    pub(crate) text: String,
    pub(crate) hex: bool,
    pub(crate) up: bool,
    pub(crate) case: bool,
    pub(crate) msg: Option<(String, bool)>, // (nội dung, là lỗi)
}

impl Default for FindDlg {
    fn default() -> Self {
        FindDlg { open: false, focus: false, text: String::new(), hex: true, up: false, case: false, msg: None }
    }
}

impl FindDlg {
    pub(crate) fn pattern(&self, e: usize) -> Result<(Pat, String), String> {
        if self.text.is_empty() {
            return Err("Enter something to find".into());
        }
        let nofix = "Pattern needs at least one fixed byte";
        if self.hex {
            let w = parse_hex_w(&self.text).ok_or("Invalid hex (pairs like DE AD BE EF; ?? = any byte)")?;
            let label = w.iter().map(|x| x.map_or("??".into(), |x| format!("{x:02X}"))).collect::<Vec<_>>().join(" ");
            let b = w.iter().map(|x| x.unwrap_or(0)).collect();
            let m = w.iter().map(|x| if x.is_some() { 0xFF } else { 0 }).collect();
            Ok((Pat::new(b, m, false).ok_or(nofix)?, label))
        } else {
            let ci = !self.case;
            let (mut b, bad) = enc_str(&self.text, e);
            if let Some(c) = bad {
                return Err(format!("'{c}' can't be encoded in {}", ENC[e].1));
            }
            if ci {
                b.make_ascii_lowercase();
            }
            let tag = if matches!(e, 2 | 3) { format!(" [{}]", ENC[e].1) } else { String::new() };
            let m = vec![0xFF; b.len()];
            Ok((Pat::new(b, m, ci).ok_or(nofix)?, format!("\"{}\"{tag}", self.text)))
        }
    }
}

// các đoạn đã xóa, tính theo offset vật lý (file gốc), luôn sắp xếp và không chạm nhau
#[derive(Default)]
pub(crate) struct Dels {
    pub(crate) r: Vec<(u64, u64)>, // [đầu, cuối)
    pub(crate) c: Vec<u64>,        // c[i] = tổng độ dài i đoạn đầu; c.len() = r.len() + 1 (hoặc rỗng khi chưa có đoạn nào)
}

impl Dels {
    pub(crate) fn fix(&mut self) {
        self.c = std::iter::once(0)
            .chain(self.r.iter().scan(0, |t, d| {
                *t += d.1 - d.0;
                Some(*t)
            }))
            .collect();
    }
    pub(crate) fn cum(&self, i: usize) -> u64 {
        self.c.get(i).copied().unwrap_or(0)
    }
    pub(crate) fn total(&self) -> u64 {
        self.c.last().copied().unwrap_or(0)
    }
    pub(crate) fn add(&mut self, s: u64, e: u64) {
        let i = self.r.partition_point(|d| d.1 < s);
        let (mut j, mut n) = (i, (s, e));
        while j < self.r.len() && self.r[j].0 <= e {
            n = (n.0.min(self.r[j].0), n.1.max(self.r[j].1));
            j += 1;
        }
        self.r.splice(i..j, [n]);
        self.fix();
    }
    pub(crate) fn sub(&mut self, s: u64, e: u64) {
        let i = self.r.partition_point(|d| d.1 <= s);
        let (mut j, mut out) = (i, vec![]);
        while j < self.r.len() && self.r[j].0 < e {
            let (a, b) = self.r[j];
            if a < s {
                out.push((a, s));
            }
            if b > e {
                out.push((e, b));
            }
            j += 1;
        }
        self.r.splice(i..j, out);
        self.fix();
    }
    // offset vật lý -> ảo (vị trí nằm trong đoạn đã xóa thì về đầu đoạn)
    pub(crate) fn virt(&self, p: u64) -> u64 {
        let i = self.r.partition_point(|d| d.1 <= p);
        let v = p - self.cum(i);
        v - self.r.get(i).map_or(0, |d| p.saturating_sub(d.0))
    }
}

// thao tác đảo ngược được cho Undo/Redo: Put(offset vật lý, giá trị overlay), Del/Res(các đoạn, byte overlay nằm trong đó)
// InsAt/RemAt/PutIns làm việc trên khối chèn: (neo vật lý, vị trí trong khối, ...)
pub(crate) enum Op {
    Put(u64, Option<u8>),
    Del(Vec<(u64, u64)>, Vec<(u64, u8)>),
    Res(Vec<(u64, u64)>, Vec<(u64, u8)>),
    InsAt(u64, usize, Vec<u8>),
    RemAt(u64, usize, usize),
    PutIns(u64, usize, u8),
}

// nguồn của một đoạn nội dung ảo: file gốc (offset vật lý) hoặc khối chèn (neo, vị trí trong khối)
#[derive(Clone, Copy)]
pub(crate) enum Src {
    Orig(u64),
    Ins(u64, usize),
}

// một đoạn liên tiếp của nội dung ảo: bắt đầu ở offset ảo v, dài n byte
pub(crate) struct Seg {
    pub(crate) v: u64,
    pub(crate) n: u64,
    pub(crate) s: Src,
}

// vị trí bị một thao tác chạm tới, đổi sang offset ảo bằng Tab::vloc
pub(crate) enum Loc {
    P(u64),
    I(u64, usize),
}

// hộp thoại Select block
pub(crate) struct Blk {
    pub(crate) start: String,
    pub(crate) end: bool, // true: ô dưới là End offset, false: Length
    pub(crate) val: String,
    pub(crate) focus: bool,
}

impl Blk {
    // (đầu, cuối) bao gồm cả hai đầu
    pub(crate) fn range(&self, mx: u64) -> Result<(u64, u64), String> {
        let s = pnum(&self.start).ok_or("Invalid start offset")?;
        let v = pnum(&self.val).ok_or(if self.end { "Invalid end offset" } else { "Invalid length" })?;
        let e = if self.end { v } else { v.checked_sub(1).and_then(|l| s.checked_add(l)).ok_or("Length must be at least 1")? };
        if e < s {
            return Err("End is before start".into());
        }
        if e > mx {
            return Err(format!("Beyond end of file (last offset 0x{mx:X})"));
        }
        Ok((s, e))
    }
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

    // các vị trí bắt đầu khớp nằm trong [c, c + CH)
    pub(crate) fn scan_chunk(&self, c: u64, pat: &Pat) -> Vec<u64> {
        let m = pat.b.len();
        if m == 0 || c >= self.len || self.len - c < m as u64 {
            return vec![];
        }
        let n = (CH + m as u64 - 1).min(self.len - c) as usize;
        let mut b = self.chunk(c, n);
        if pat.ci {
            b.make_ascii_lowercase();
        }
        let (mut v, a) = (vec![], pat.a);
        for i in 0..=(n - m) {
            if i as u64 >= CH {
                break;
            }
            if b[i + a] == pat.b[a] && pat.eq(&b[i..i + m]) {
                v.push(c + i as u64);
            }
        }
        v
    }

    pub(crate) fn find_next(&self, pat: &Pat, from: u64) -> Option<u64> {
        let mut c = from;
        while c < self.len {
            if let Some(&h) = self.scan_chunk(c, pat).first() {
                return Some(h);
            }
            c += CH;
        }
        None
    }

    // khớp cuối cùng có vị trí bắt đầu < before
    pub(crate) fn find_prev(&self, pat: &Pat, before: u64) -> Option<u64> {
        let mut end = before;
        while end > 0 {
            let c = end.saturating_sub(CH);
            if let Some(&h) = self.scan_chunk(c, pat).iter().rev().find(|&&h| h < end) {
                return Some(h);
            }
            end = c;
        }
        None
    }

    pub(crate) fn select_hit(&mut self, h: u64, m: u64) {
        self.sel = h.min(self.maxsel());
        self.anc = (h + m.max(1) - 1).min(self.maxsel());
        self.nib = None;
        self.center = true;
        self.last_hit = Some(h);
    }

    // Some(true) = tìm thấy sau khi quay vòng
    pub(crate) fn find_step(&mut self, pat: &Pat, up: bool) -> Option<bool> {
        let lo = self.sel.min(self.anc);
        let first = if up {
            self.find_prev(pat, lo)
        } else {
            self.find_next(pat, if self.last_hit == Some(lo) { lo + 1 } else { lo })
        };
        let (h, wrapped) = match first {
            Some(h) => (h, false),
            None => {
                let w = if up { self.find_prev(pat, self.len) } else { self.find_next(pat, 0) };
                (w?, true)
            }
        };
        self.select_hit(h, pat.b.len() as u64);
        Some(wrapped)
    }

    pub(crate) fn find_all(&mut self, pat: Pat, label: String) {
        self.finds.retain(|r| !(r.label == label && r.pat.b == pat.b && r.pat.m == pat.m && r.pat.ci == pat.ci));
        self.finds.push(FindRes { label, pat, hits: vec![], pos: 0, done: false, capped: false, sel: usize::MAX });
        if self.finds.len() > 8 {
            self.finds.remove(0);
        }
        self.fcur = self.finds.len() - 1;
    }

    // quét dần mỗi khung hình để giao diện không bị đơ; trả về true nếu còn việc
    pub(crate) fn step_finds(&mut self) -> bool {
        let mut fs = std::mem::take(&mut self.finds);
        let (mut budget, mut pending) = (4, false);
        for r in fs.iter_mut().filter(|r| !r.done) {
            while budget > 0 && !r.done {
                let hs = self.scan_chunk(r.pos, &r.pat);
                r.hits.extend(hs);
                r.pos += CH;
                budget -= 1;
                if r.hits.len() >= CAP {
                    r.hits.truncate(CAP);
                    r.capped = true;
                    r.done = true;
                } else if r.pos >= self.len {
                    r.done = true;
                }
            }
            pending |= !r.done;
        }
        self.finds = fs;
        pending
    }

    // dán: cột hex nhận chuỗi hex, cột ASCII nhận text
    pub(crate) fn paste_text(&mut self, s: &str) {
        let bytes = if self.ascii {
            enc_str(s, self.enc).0
        } else {
            match parse_hex(s) {
                Some(b) => b,
                None => {
                    self.note = Some("Clipboard is not valid hex".into());
                    return;
                }
            }
        };
        if bytes.is_empty() || !self.rw {
            return;
        }
        self.nib = None;
        let (lo, hi) = (self.sel.min(self.anc), self.sel.max(self.anc));
        // có vùng bôi đen: xóa vùng đó rồi chèn vào chỗ cũ; không có thì chỉ chèn trước con trỏ, không đè byte cũ
        let g = hi > lo && self.len > 0 && self.remove_range(lo, hi.min(self.len - 1), false) > 0;
        if g {
            self.relen();
        }
        let (a, idx) = self.ins_target(lo);
        let n = bytes.len() as u64;
        let (inv, _) = self.apply(Op::InsAt(a, idx, bytes));
        self.undo.push((inv, g));
        self.redo.clear();
        self.info = None;
        self.relen();
        self.note = None;
        self.sel = (lo + n).min(self.maxsel());
        self.anc = self.sel;
        self.reveal = true;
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

    // ghi toàn bộ nội dung ảo ra đường dẫn mới
    pub(crate) fn write_to(&self, p: &Path) -> io::Result<()> {
        let mut out = File::create(p)?;
        let mut o = 0u64;
        while o < self.len {
            let n = (self.len - o).min(CH) as usize;
            let (b, _, e) = self.chunk2(o, n, false);
            if let Some(e) = e {
                return Err(io::Error::other(e));
            }
            out.write_all(&b)?;
            o += n as u64;
        }
        out.flush()
    }

    pub(crate) fn byte(&self, o: u64) -> Option<u8> {
        (o < self.len).then(|| self.chunk(o, 1)[0])
    }

    pub(crate) fn relen(&mut self) {
        let ins: u64 = self.ins.values().map(|b| b.len() as u64).sum();
        self.len = self.plen - self.dels.total() + ins;
        self.relay();
    }

    // dựng lại bản đồ nội dung ảo từ file gốc, phần đã xóa và các khối chèn
    pub(crate) fn relay(&mut self) {
        // thêm các đoạn gốc còn lại của [x, y) sau khi trừ phần đã xóa
        fn kept(d: &Dels, x: u64, y: u64, lay: &mut Vec<Seg>, v: &mut u64) {
            let (mut p, mut i) = (x, d.r.partition_point(|r| r.1 <= x));
            while p < y {
                match d.r.get(i) {
                    Some(&(s, e)) if s <= p => {
                        p = e;
                        i += 1;
                    }
                    Some(&(s, _)) => {
                        let t = s.min(y);
                        lay.push(Seg { v: *v, n: t - p, s: Src::Orig(p) });
                        *v += t - p;
                        p = t;
                    }
                    None => {
                        lay.push(Seg { v: *v, n: y - p, s: Src::Orig(p) });
                        *v += y - p;
                        p = y;
                    }
                }
            }
        }
        let (mut lay, mut v, mut cur) = (vec![], 0u64, 0u64);
        for (&a, blk) in &self.ins {
            kept(&self.dels, cur, a, &mut lay, &mut v);
            lay.push(Seg { v, n: blk.len() as u64, s: Src::Ins(a, 0) });
            v += blk.len() as u64;
            cur = cur.max(a);
        }
        kept(&self.dels, cur, self.plen, &mut lay, &mut v);
        self.lay = lay;
    }

    // đoạn chứa offset ảo v và vị trí của v trong đoạn đó
    pub(crate) fn locate(&self, v: u64) -> Option<(usize, u64)> {
        if v >= self.len {
            return None;
        }
        let i = self.lay.partition_point(|g| g.v + g.n <= v);
        self.lay.get(i).map(|g| (i, v - g.v))
    }

    // chỗ chèn byte ngay trước offset ảo q: (neo vật lý, vị trí trong khối chèn); q >= len là chèn vào cuối
    pub(crate) fn ins_target(&self, q: u64) -> (u64, usize) {
        let blen = |a: u64| self.ins.get(&a).map_or(0, |b| b.len());
        match self.locate(q) {
            Some((i, so)) => match self.lay[i].s {
                Src::Orig(p0) => (p0 + so, blen(p0 + so)),
                Src::Ins(a, o0) => (a, o0 + so as usize),
            },
            None => (self.plen, blen(self.plen)),
        }
    }

    // vị trí thao tác -> offset ảo (gọi sau relen)
    pub(crate) fn vloc(&self, l: Loc) -> u64 {
        let before = |p: u64| self.ins.range(..p).map(|(_, b)| b.len() as u64).sum::<u64>();
        match l {
            Loc::P(p) => self.dels.virt(p) + before(p) + self.ins.get(&p).map_or(0, |b| b.len() as u64),
            Loc::I(a, i) => self.dels.virt(a) + before(a) + i as u64,
        }
    }

    // xóa các byte ảo [lo, hi] (gồm cả byte chèn) và đẩy vào undo; g: gộp mục đầu với mục bên dưới
    pub(crate) fn remove_range(&mut self, lo: u64, hi: u64, g: bool) -> usize {
        let (mut orig, mut rem) = (vec![], vec![]);
        let mut i = self.lay.partition_point(|x| x.v + x.n <= lo);
        while i < self.lay.len() && self.lay[i].v <= hi {
            let x = &self.lay[i];
            let (a, z) = (lo.max(x.v), (hi + 1).min(x.v + x.n));
            match x.s {
                Src::Orig(p0) => orig.push((p0 + (a - x.v), z - a)),
                Src::Ins(an, o0) => rem.push((an, o0 + (a - x.v) as usize, (z - a) as usize)),
            }
            i += 1;
        }
        let mut ops = vec![];
        if !orig.is_empty() {
            let ov = orig.iter().flat_map(|&(p, l)| self.edit.range(p..p + l).map(|(&k, &v)| (k, v))).collect();
            ops.push(Op::Del(orig, ov));
        }
        ops.extend(rem.into_iter().map(|(a, i, n)| Op::RemAt(a, i, n)));
        let n = ops.len();
        for (k, op) in ops.into_iter().enumerate() {
            let (inv, _) = self.apply(op);
            self.undo.push((inv, g || k > 0));
        }
        self.redo.clear();
        n
    }

    pub(crate) fn dirty(&self) -> bool {
        !self.edit.is_empty() || !self.dels.r.is_empty() || !self.ins.is_empty()
    }

    // g = true: gộp với mục undo ngay bên dưới (dán nhiều byte chỉ cần một lần Undo)
    pub(crate) fn put_g(&mut self, o: u64, v: u8, g: bool) -> bool {
        if !self.rw {
            return false;
        }
        let mut grow = false;
        let op = if let Some((i, so)) = self.locate(o) {
            match self.lay[i].s {
                Src::Orig(p0) => {
                    let p = p0 + so;
                    Op::Put(p, self.edit.insert(p, v))
                }
                Src::Ins(a, o0) => {
                    let idx = o0 + so as usize;
                    match self.ins.get_mut(&a).and_then(|b| b.get_mut(idx)) {
                        Some(x) => Op::PutIns(a, idx, std::mem::replace(x, v)),
                        None => return false,
                    }
                }
            }
        } else if self.untitled && o == self.len {
            let p = self.plen;
            self.plen = p + 1;
            grow = true;
            Op::Put(p, self.edit.insert(p, v))
        } else {
            return false;
        };
        self.undo.push((op, g));
        self.redo.clear();
        self.info = None;
        if grow {
            self.relen();
        }
        true
    }

    pub(crate) fn put(&mut self, o: u64, v: u8) {
        self.put_g(o, v, false);
    }

    // áp một thao tác, trả về thao tác đảo ngược và vị trí bị ảnh hưởng
    pub(crate) fn apply(&mut self, op: Op) -> (Op, Loc) {
        match op {
            Op::Put(p, v) => {
                let old = match v {
                    Some(x) => self.edit.insert(p, x),
                    None => self.edit.remove(&p),
                };
                if self.untitled && v.is_none() && p + 1 == self.plen {
                    self.plen = p; // hoàn tác một byte nối thêm ở cuối tab mới
                }
                if self.untitled && v.is_some() && p >= self.plen {
                    self.plen = p + 1; // làm lại một byte nối thêm ở cuối tab mới
                }
                (Op::Put(p, old), Loc::P(p))
            }
            Op::Del(segs, ov) => {
                for &(p, l) in &segs {
                    self.dels.add(p, p + l);
                }
                for (k, _) in &ov {
                    self.edit.remove(k);
                }
                self.stale();
                let p = segs[0].0;
                (Op::Res(segs, ov), Loc::P(p))
            }
            Op::Res(segs, ov) => {
                for &(p, l) in &segs {
                    self.dels.sub(p, p + l);
                }
                self.edit.extend(ov.iter().copied());
                self.stale();
                let p = segs[0].0;
                (Op::Del(segs, ov), Loc::P(p))
            }
            Op::InsAt(a, i, bytes) => {
                let blk = self.ins.entry(a).or_default();
                let i = i.min(blk.len());
                let n = bytes.len();
                let _ = blk.splice(i..i, bytes);
                self.stale();
                (Op::RemAt(a, i, n), Loc::I(a, i))
            }
            Op::RemAt(a, i, n) => {
                let blk = self.ins.entry(a).or_default();
                let i = i.min(blk.len());
                let removed: Vec<u8> = blk.drain(i..(i + n).min(blk.len())).collect();
                if blk.is_empty() {
                    self.ins.remove(&a);
                }
                self.stale();
                (Op::InsAt(a, i, removed), Loc::I(a, i))
            }
            Op::PutIns(a, i, v) => {
                let blk = self.ins.entry(a).or_default();
                let old = match blk.get_mut(i) {
                    Some(x) => std::mem::replace(x, v),
                    None => v,
                };
                (Op::PutIns(a, i, old), Loc::I(a, i))
            }
        }
    }

    // offset dịch chuyển nên kết quả Find cũ không còn đúng
    pub(crate) fn stale(&mut self) {
        self.finds.clear();
        (self.fcur, self.last_hit) = (0, None);
    }

    // xóa thật: vùng chọn, hoặc 1 byte tại con trỏ (back: byte đứng trước con trỏ)
    pub(crate) fn delete(&mut self, back: bool) {
        if !self.rw || self.len == 0 || (back && self.nib.take().is_some()) {
            return;
        }
        let (mut lo, mut hi) = (self.sel.min(self.anc), self.sel.max(self.anc));
        if back && lo == hi {
            let Some(l) = lo.checked_sub(1) else { return };
            (lo, hi) = (l, l);
        }
        hi = hi.min(self.len - 1);
        if lo > hi {
            return;
        }
        self.nib = None;
        self.remove_range(lo, hi, false);
        self.info = None;
        self.relen();
        self.sel = lo.min(self.maxsel());
        self.anc = self.sel;
        self.reveal = true;
    }

    pub(crate) fn undo(&mut self) {
        self.step(true);
    }

    pub(crate) fn redo(&mut self) {
        self.step(false);
    }

    pub(crate) fn step(&mut self, un: bool) {
        let (mut chained, mut last) = (false, None);
        while let Some((op, g)) = if un { self.undo.pop() } else { self.redo.pop() } {
            let (inv, p) = self.apply(op);
            if un { &mut self.redo } else { &mut self.undo }.push((inv, chained));
            (chained, last) = (if un { g } else { true }, Some(p));
            if !g {
                break;
            }
        }
        if let Some(p) = last {
            self.relen();
            self.sel = self.vloc(p).min(self.maxsel());
            self.anc = self.sel;
            self.nib = None;
            self.reveal = true;
        }
    }

    pub(crate) fn save(&mut self) {
        if !self.dels.r.is_empty() || !self.ins.is_empty() {
            return self.save_del();
        }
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

    // độ dài đã đổi nên không ghi tại chỗ được: ghi file tạm, đổi tên file gốc thành .bak, đưa file mới vào chỗ cũ
    pub(crate) fn swap_bak(&self) -> io::Result<PathBuf> {
        let mk = |s: &str| {
            let mut o = self.path.as_os_str().to_owned();
            o.push(s);
            PathBuf::from(o)
        };
        let (tmp, mut bak, mut n) = (mk(".qdhex.tmp"), mk(".bak"), 0);
        while bak.exists() {
            n += 1;
            bak = mk(&format!(".bak{n}")); // không ghi đè bản backup cũ
        }
        let rm = |e: io::Error| {
            let _ = std::fs::remove_file(&tmp);
            e
        };
        self.write_to(&tmp).map_err(rm)?;
        let _ = std::fs::metadata(&self.path).and_then(|m| std::fs::set_permissions(&tmp, m.permissions()));
        std::fs::rename(&self.path, &bak).map_err(rm)?;
        if let Err(e) = std::fs::rename(&tmp, &self.path) {
            let _ = std::fs::rename(&bak, &self.path);
            return Err(rm(e));
        }
        Ok(bak)
    }

    pub(crate) fn save_del(&mut self) {
        let bak = match self.swap_bak() {
            Ok(b) => b,
            Err(e) => return self.note = Some(format!("Save failed: {e}")),
        };
        let (f, rw) = match OpenOptions::new().read(true).write(true).open(&self.path) {
            Ok(f) => (f, true),
            Err(_) => match File::open(&self.path) {
                Ok(f) => (f, false),
                Err(e) => return self.note = Some(format!("Saved, but reopen failed: {e}")),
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
    }

    pub(crate) fn copy(&self) -> String {
        if self.len == 0 {
            return String::new();
        }
        let (lo, hi) = (self.sel.min(self.anc), self.sel.max(self.anc).min(self.len - 1));
        if lo > hi {
            return String::new();
        }
        let b = self.chunk(lo, (hi - lo + 1).min(1 << 20) as usize); // tối đa 1 MiB
        b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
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
