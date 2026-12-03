use crate::util::{CAP, CH, ENC, enc_str, parse_hex_w};
use super::Tab;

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

impl Tab {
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
}
