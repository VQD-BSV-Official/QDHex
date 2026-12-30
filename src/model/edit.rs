use crate::util::{ENC, enc_str, parse_hex};
use super::{Tab, tab::raw_clip};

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

impl Tab {
    // nội dung clipboard -> byte: cột hex nhận chuỗi hex, cột ASCII nhận text
    fn clip_bytes(&mut self, s: &str) -> Option<Vec<u8>> {
        let r = if self.ascii {
            raw_clip(s, self.enc).map_or_else(
                || match enc_str(s, self.enc) {
                    (b, None) => Ok(b),
                    (_, Some(c)) => Err(format!("{c:?} can't be encoded in {}", ENC[self.enc].1)),
                },
                Ok,
            )
        } else {
            parse_hex(s).or_else(|| raw_clip(s, self.enc)).ok_or_else(|| "Clipboard is not valid hex".into())
        };
        r.map_err(|e| self.note = Some(e)).ok()
    }
    // Paste Write (Ctrl+B): ghi đè từ con trỏ (hoặc đầu vùng chọn), phần dư nối vào cuối file
    pub(crate) fn paste_write(&mut self, s: &str) {
        let Some(mut bytes) = self.clip_bytes(s) else { return };
        if bytes.is_empty() || !self.rw {
            return;
        }
        let lo = self.sel.min(self.anc).min(self.len);
        let n = bytes.len() as u64;
        let over = n.min(self.len - lo) as usize;
        let mut rest = bytes.split_off(over);
        let mut note = None;
        // ổ đĩa / phân vùng không đổi được độ dài
        if !rest.is_empty() && (self.dev || self.base > 0) {
            rest.clear();
            note = Some("Paste Write stopped at the end of the disk".into());
        }
        let mut g = false; // gộp tất cả thành một lần Undo
        for (k, &b) in bytes.iter().enumerate() {
            g |= self.put_g(lo + k as u64, b, g);
        }
        if !rest.is_empty() {
            let (a, idx) = self.ins_target(self.len);
            let (inv, _) = self.apply(Op::InsAt(a, idx, rest));
            self.undo.push((inv, g));
            self.redo.clear();
            self.info = None;
            self.relen();
        }
        self.nib = None;
        self.note = note;
        self.sel = (lo + n).min(self.maxsel());
        self.anc = self.sel;
        self.reveal = true;
    }
    // dán chèn (Ctrl+V)
    pub(crate) fn paste_text(&mut self, s: &str) {
        let Some(bytes) = self.clip_bytes(s) else { return };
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
        self.marks.clear(); // TODO: dịch offset thay vì xoá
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
}
