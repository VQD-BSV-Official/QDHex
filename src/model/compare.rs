// so sánh hai tab: liệt kê các đoạn Replace / Insert / Delete và dựng bảng căn hàng để vẽ
use std::collections::HashMap;
use std::time::{Duration, Instant};

use super::Tab;

const K: usize = 16; // số byte khớp liên tiếp để coi là hai file đã khớp lại
const S1: usize = 24; // tìm nhanh: tổng số byte lệch tối đa
const W2: usize = 4096; // tìm bằng băm: cửa sổ mỗi bên
const CHUNK: usize = 1 << 16; // số byte so mỗi lượt khi hai file đang giống nhau
const RBUF: u64 = 2 << 20; // bộ đệm đọc mỗi file
pub(crate) const MAXREG: usize = 100_000; // số đoạn khác biệt tối đa

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Replace,
    Insert,
    Delete,
}

impl Kind {
    pub(crate) const ALL: [Kind; 3] = [Kind::Replace, Kind::Insert, Kind::Delete];
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Replace => "Replace",
            Kind::Insert => "Insert",
            Kind::Delete => "Delete",
        }
    }
    pub(crate) fn idx(self) -> usize {
        self as usize
    }
}

// một đoạn khác biệt. Replace: len byte ở cả hai file; Insert: len byte chỉ có ở B; Delete: len byte chỉ có ở A.
// a, b = offset bắt đầu trong A và B (Insert: vị trí trong A mà đoạn được chèn vào)
pub(crate) struct Reg {
    pub(crate) kind: Kind,
    pub(crate) a: u64,
    pub(crate) b: u64,
    pub(crate) len: u64,
    pub(crate) v: u64, // chỉ số ô căn hàng đầu tiên
}

// một khúc của bảng căn hàng: đoạn giống nhau (kind = None) hoặc một đoạn khác biệt
struct Seg {
    v: u64,
    a: u64,
    b: u64,
    len: u64,
    kind: Option<Kind>,
    reg: usize, // usize::MAX = đoạn giống nhau
}

// một ô căn hàng; a / b = None là ô trống ("--") ở phía không có byte
pub(crate) struct Cell {
    pub(crate) a: Option<u8>,
    pub(crate) b: Option<u8>,
    pub(crate) kind: Option<Kind>,
    pub(crate) reg: usize,
}

// đọc có đệm: các lần đọc gần nhau không phải gọi lại Tab::chunk
#[derive(Default)]
struct Rd {
    buf: Vec<u8>,
    base: u64,
}

impl Rd {
    fn win(&mut self, t: &Tab, o: u64, n: usize) -> Vec<u8> {
        let n = n.min(t.len.saturating_sub(o) as usize);
        if n == 0 {
            return Vec::new();
        }
        let end = o + n as u64;
        if o < self.base || end > self.base + self.buf.len() as u64 {
            let want = (n as u64).max(RBUF).min(t.len - o);
            self.base = o;
            self.buf = t.chunk(o, want as usize);
        }
        let s = (o - self.base) as usize;
        self.buf[s..s + n].to_vec()
    }
}

// chữ ký nội dung một tab, đổi khi tab bị sửa
fn sig(t: &Tab) -> [u64; 6] {
    [t.len, t.undo.len() as u64, t.redo.len() as u64, t.edit.len() as u64, t.dels.total(), t.ins.len() as u64]
}

pub(crate) struct Cmp {
    pub(crate) ia: usize, // chỉ số tab A, B trong App.tabs
    pub(crate) ib: usize,
    pub(crate) na: String,
    pub(crate) nb: String,
    pub(crate) len_a: u64,
    pub(crate) len_b: u64,
    detect: bool, // true = căn hàng để tìm Insert/Delete; false = so cùng offset
    sa: u64,
    sb: u64,
    ea: u64,
    eb: u64,
    i: u64, // vị trí đang so trong A và B
    j: u64,
    ra: Rd,
    rb: Rd,
    sig: [[u64; 6]; 2],
    pub(crate) regs: Vec<Reg>,
    segs: Vec<Seg>,
    pub(crate) total: u64, // tổng số ô căn hàng
    pub(crate) done: bool,
    pub(crate) capped: bool,
    pub(crate) err: Option<String>,
    pub(crate) counts: [usize; 3],
    // trạng thái hiển thị
    pub(crate) filt: Option<Kind>,
    pub(crate) view: Vec<u32>, // chỉ số các đoạn đang hiện theo bộ lọc
    pub(crate) cur: usize,     // vị trí trong view
    pub(crate) top: u64,
    pub(crate) acc: f32,
    pub(crate) reveal: Option<u64>, // cuộn khung hex tới ô này
    pub(crate) list_jump: bool,     // cuộn danh sách tới dòng đang chọn
}

impl Cmp {
    pub(crate) fn new(ia: usize, ib: usize, ta: &Tab, tb: &Tab, begin: u64, len: Option<u64>, detect: bool) -> Cmp {
        let end = |t: &Tab| len.map_or(t.len, |n| begin.saturating_add(n).min(t.len));
        let (sa, sb) = (begin.min(ta.len), begin.min(tb.len));
        let (ea, eb) = (end(ta).max(sa), end(tb).max(sb));
        Cmp {
            ia,
            ib,
            na: ta.name.clone(),
            nb: tb.name.clone(),
            len_a: ta.len,
            len_b: tb.len,
            detect,
            sa,
            sb,
            ea,
            eb,
            i: sa,
            j: sb,
            ra: Rd::default(),
            rb: Rd::default(),
            sig: [sig(ta), sig(tb)],
            regs: Vec::new(),
            segs: Vec::new(),
            total: 0,
            done: false,
            capped: false,
            err: None,
            counts: [0; 3],
            filt: None,
            view: Vec::new(),
            cur: 0,
            top: 0,
            acc: 0.0,
            reveal: None,
            list_jump: false,
        }
    }

    pub(crate) fn progress(&self) -> f32 {
        let tot = (self.ea - self.sa).max(self.eb - self.sb).max(1) as f32;
        let at = (self.i - self.sa).max(self.j - self.sb) as f32;
        (at / tot).min(1.0)
    }

    // hai tab đã bị sửa / đóng sau khi so sánh
    pub(crate) fn stale(&self, ta: Option<&Tab>, tb: Option<&Tab>) -> bool {
        match (ta, tb) {
            (Some(a), Some(b)) => sig(a) != self.sig[0] || sig(b) != self.sig[1],
            _ => true,
        }
    }

    pub(crate) fn fail(&mut self, msg: &str) {
        self.err = Some(msg.to_string());
        self.finish();
    }

    // chạy khoảng 8 ms rồi trả quyền cho giao diện
    pub(crate) fn step(&mut self, ta: &Tab, tb: &Tab) {
        let t0 = Instant::now();
        while !self.done && t0.elapsed() < Duration::from_millis(8) {
            if self.one(ta, tb) {
                self.finish();
            } else if self.regs.len() >= MAXREG {
                self.capped = true;
                self.finish();
            }
        }
    }

    // một bước; trả về true khi đã xong (hoặc lỗi)
    fn one(&mut self, ta: &Tab, tb: &Tab) -> bool {
        let (i, j) = (self.i, self.j);
        if i >= self.ea || j >= self.eb {
            self.tail(ta, tb);
            return true;
        }
        let n = (self.ea - i).min(self.eb - j).min(CHUNK as u64) as usize;
        let a = self.ra.win(ta, i, n);
        let b = self.rb.win(tb, j, n);
        if a.len() < n || b.len() < n {
            self.err = Some("A file changed while comparing".into());
            return true;
        }
        let eq = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        if eq == n {
            self.i += n as u64;
            self.j += n as u64;
            return false;
        }
        self.i += eq as u64;
        self.j += eq as u64;
        if !self.detect {
            let ne = a[eq..].iter().zip(&b[eq..]).take_while(|(x, y)| x != y).count();
            self.push(Kind::Replace, self.i, self.j, ne as u64);
            self.i += ne as u64;
            self.j += ne as u64;
            return false;
        }
        self.resolve(ta, tb)
    }

    // hai file lệch nhau tại (i, j): tìm điểm khớp lại gần nhất rồi ghi đoạn khác biệt
    fn resolve(&mut self, ta: &Tab, tb: &Tab) -> bool {
        let (i, j) = (self.i, self.j);
        let la = (self.ea - i).min((W2 + K) as u64) as usize;
        let lb = (self.eb - j).min((W2 + K) as u64) as usize;
        let wa = self.ra.win(ta, i, la);
        let wb = self.rb.win(tb, j, lb);
        if wa.len() < la || wb.len() < lb {
            self.err = Some("A file changed while comparing".into());
            return true;
        }
        if la < K || lb < K {
            self.tail(ta, tb);
            return true;
        }
        match find_sync(&wa, &wb) {
            Some((da, db)) => {
                self.emit(i, j, da, db, &wa, &wb);
                self.i += da as u64;
                self.j += db as u64;
            }
            None => {
                // không khớp lại trong cửa sổ: coi như thay thế, đi tiếp (chừa K byte để không lỡ điểm khớp ở mép)
                let c = la.min(lb).saturating_sub(K).max(1);
                self.emit(i, j, c, c, &wa, &wb);
                self.i += c as u64;
                self.j += c as u64;
            }
        }
        false
    }

    // da byte của A và db byte của B kể từ (i, j) là phần khác nhau
    fn emit(&mut self, i: u64, j: u64, da: usize, db: usize, wa: &[u8], wb: &[u8]) {
        if da == db {
            let mut t = 0;
            while t < da {
                if wa[t] == wb[t] {
                    t += 1;
                    continue;
                }
                let s = t;
                while t < da && wa[t] != wb[t] {
                    t += 1;
                }
                self.push(Kind::Replace, i + s as u64, j + s as u64, (t - s) as u64);
            }
            return;
        }
        if da > 0 {
            self.push(Kind::Delete, i, j, da as u64);
        }
        if db > 0 {
            self.push(Kind::Insert, i + da as u64, j, db as u64);
        }
    }

    // phần còn lại của hai file: so từng byte phần chung, phần dư là Insert / Delete
    fn tail(&mut self, ta: &Tab, tb: &Tab) {
        let (i, j) = (self.i, self.j);
        let (rem_a, rem_b) = (self.ea.saturating_sub(i), self.eb.saturating_sub(j));
        let c = rem_a.min(rem_b);
        if c > 0 {
            let a = self.ra.win(ta, i, c as usize);
            let b = self.rb.win(tb, j, c as usize);
            let m = a.len().min(b.len());
            self.emit(i, j, m, m, &a, &b);
        }
        if rem_a > c {
            self.push(Kind::Delete, i + c, j + c, rem_a - c);
        }
        if rem_b > c {
            self.push(Kind::Insert, i + c, j + c, rem_b - c);
        }
        self.i = self.ea.max(i);
        self.j = self.eb.max(j);
    }

    // ghi một đoạn; nối vào đoạn trước nếu liền kề và cùng loại
    fn push(&mut self, kind: Kind, a: u64, b: u64, len: u64) {
        if let Some(l) = self.regs.last_mut() {
            let na = l.a + if l.kind == Kind::Insert { 0 } else { l.len };
            let nb = l.b + if l.kind == Kind::Delete { 0 } else { l.len };
            if l.kind == kind && na == a && nb == b {
                l.len += len;
                return;
            }
        }
        self.regs.push(Reg { kind, a, b, len, v: 0 });
    }

    // dựng bảng căn hàng, thống kê và danh sách hiển thị
    fn finish(&mut self) {
        self.done = true;
        self.ra = Rd::default();
        self.rb = Rd::default();
        let (mut v, mut pa, mut pb) = (0u64, self.sa, self.sb);
        let mut segs: Vec<Seg> = Vec::with_capacity(self.regs.len() * 2 + 1);
        for (k, r) in self.regs.iter_mut().enumerate() {
            let common = r.a.saturating_sub(pa).min(r.b.saturating_sub(pb));
            if common > 0 {
                segs.push(Seg { v, a: pa, b: pb, len: common, kind: None, reg: usize::MAX });
                v += common;
            }
            r.v = v;
            segs.push(Seg { v, a: r.a, b: r.b, len: r.len, kind: Some(r.kind), reg: k });
            v += r.len;
            pa = r.a + if r.kind == Kind::Insert { 0 } else { r.len };
            pb = r.b + if r.kind == Kind::Delete { 0 } else { r.len };
        }
        let common = self.i.saturating_sub(pa).min(self.j.saturating_sub(pb));
        if common > 0 {
            segs.push(Seg { v, a: pa, b: pb, len: common, kind: None, reg: usize::MAX });
            v += common;
        }
        self.segs = segs;
        self.total = v;
        for r in &self.regs {
            self.counts[r.kind.idx()] += 1;
        }
        self.refilter();
    }

    pub(crate) fn refilter(&mut self) {
        let f = self.filt;
        let v: Vec<u32> = (0..self.regs.len()).filter(|&k| f.map_or(true, |f| self.regs[k].kind == f)).map(|k| k as u32).collect();
        self.view = v;
        self.cur = self.cur.min(self.view.len().saturating_sub(1));
    }

    // đoạn đang chọn (chỉ số trong regs)
    pub(crate) fn sel_reg(&self) -> Option<usize> {
        self.view.get(self.cur).map(|&k| k as usize)
    }

    // chọn dòng i của view; reveal = cuộn khung hex tới đó, list = cuộn danh sách tới đó
    pub(crate) fn pick(&mut self, i: usize, reveal: bool, list: bool) {
        if i >= self.view.len() {
            return;
        }
        self.cur = i;
        if reveal {
            self.reveal = Some(self.regs[self.view[i] as usize].v);
        }
        if list {
            self.list_jump = true;
        }
    }

    // offset trong A và B của ô căn hàng v
    pub(crate) fn offs(&self, v: u64) -> (u64, u64) {
        let i = self.segs.partition_point(|s| s.v + s.len <= v);
        match self.segs.get(i) {
            Some(s) => {
                let k = v - s.v;
                (s.a + if s.kind == Some(Kind::Insert) { 0 } else { k }, s.b + if s.kind == Some(Kind::Delete) { 0 } else { k })
            }
            None => (self.ea, self.eb),
        }
    }

    // n ô căn hàng kể từ ô v0, kèm byte của hai file
    pub(crate) fn cells(&self, ta: &Tab, tb: &Tab, v0: u64, n: u64) -> Vec<Cell> {
        let end = v0.saturating_add(n).min(self.total);
        let mut out = Vec::with_capacity(n.min(1 << 16) as usize);
        let mut i = self.segs.partition_point(|s| s.v + s.len <= v0);
        let mut v = v0;
        while v < end && i < self.segs.len() {
            let s = &self.segs[i];
            let k0 = v - s.v;
            let l = (s.len - k0).min(end - v) as usize;
            let da = if s.kind == Some(Kind::Insert) { None } else { Some(ta.chunk(s.a + k0, l)) };
            let db = if s.kind == Some(Kind::Delete) { None } else { Some(tb.chunk(s.b + k0, l)) };
            for t in 0..l {
                out.push(Cell { a: da.as_ref().map(|d| d[t]), b: db.as_ref().map(|d| d[t]), kind: s.kind, reg: s.reg });
            }
            v += l as u64;
            i += 1;
        }
        out
    }

    // chuỗi mô tả thay đổi của đoạn k: vài byte đầu của mỗi bên
    pub(crate) fn change(&self, ta: &Tab, tb: &Tab, k: usize) -> String {
        let r = &self.regs[k];
        let n = r.len.min(4) as usize;
        let hx = |b: Vec<u8>| {
            let mut s = b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ");
            if r.len > 4 {
                s.push_str(" …");
            }
            s
        };
        match r.kind {
            Kind::Replace => format!("{} -> {}", hx(ta.bytes(r.a, n)), hx(tb.bytes(r.b, n))),
            Kind::Insert => format!("+ {}", hx(tb.bytes(r.b, n))),
            Kind::Delete => format!("- {}", hx(ta.bytes(r.a, n))),
        }
    }
}

// tìm (da, db) nhỏ nhất sao cho K byte của A tại da bằng K byte của B tại db
fn find_sync(wa: &[u8], wb: &[u8]) -> Option<(usize, usize)> {
    let ok = |da: usize, db: usize| da + K <= wa.len() && db + K <= wb.len() && wa[da..da + K] == wb[db..db + K];
    // lệch nhỏ: thử lần lượt theo tổng số byte lệch, ưu tiên cùng độ dài (Replace)
    for s in 1..=S1 {
        if s % 2 == 0 && ok(s / 2, s / 2) {
            return Some((s / 2, s / 2));
        }
        for da in 0..=s {
            let db = s - da;
            if da != db && ok(da, db) {
                return Some((da, db));
            }
        }
    }
    // lệch lớn: băm mọi đoạn K byte của B rồi tra từng đoạn của A
    let (ga, gb) = (grams(wa), grams(wb));
    let mut mp: HashMap<u64, usize> = HashMap::with_capacity(gb.len());
    for (db, h) in gb.iter().enumerate() {
        mp.entry(*h).or_insert(db);
    }
    let mut best: Option<(usize, usize)> = None;
    for (da, h) in ga.iter().enumerate() {
        if let Some((x, y)) = best {
            if da >= x + y {
                break;
            }
        }
        if let Some(&db) = mp.get(h) {
            if ok(da, db) && best.map_or(true, |(x, y)| da + db < x + y) {
                best = Some((da, db));
            }
        }
    }
    best
}

// băm cuộn của mọi đoạn K byte liên tiếp
fn grams(w: &[u8]) -> Vec<u64> {
    if w.len() < K {
        return Vec::new();
    }
    const P: u64 = 0x100000001b3;
    let mut pk = 1u64;
    for _ in 1..K {
        pk = pk.wrapping_mul(P);
    }
    let mut h = 0u64;
    for &x in &w[..K] {
        h = h.wrapping_mul(P).wrapping_add(x as u64 + 1);
    }
    let mut v = Vec::with_capacity(w.len() - K + 1);
    v.push(h);
    for p in K..w.len() {
        h = h.wrapping_sub((w[p - K] as u64 + 1).wrapping_mul(pk)).wrapping_mul(P).wrapping_add(w[p] as u64 + 1);
        v.push(h);
    }
    v
}
