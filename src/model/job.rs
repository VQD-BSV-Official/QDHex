// job ghi theo khối (Save, Save As, Export): chạy từng lát trên UI thread, ghi vào file tạm
use std::{fs::{self, File}, io::{self, Write}, path::PathBuf, time::{Duration, Instant}};
use super::Tab;

const BLK: u64 = 1 << 18; // bội số 16 để dòng hex không lệch giữa các khối
const SLICE: Duration = Duration::from_millis(30);

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum JobKind {
    Save,
    SaveAs,
    Export,
}

pub(crate) struct Job {
    pub(crate) kind: JobKind,
    pub(crate) src: PathBuf, // Tab::path của tab nguồn
    pub(crate) dest: PathBuf,
    pub(crate) tmp: PathBuf,
    out: Option<File>,
    start: u64,
    pos: u64,
    end: u64,
    hex: bool,
    fill: bool,
    pub(crate) bad: u64, // số sector không đọc được, đã điền 00
    pub(crate) first_bad: u64,
    t0: Instant,
}

impl Job {
    // ghi nội dung ảo [start, end) của tab
    pub(crate) fn new(t: &Tab, kind: JobKind, dest: PathBuf, start: u64, end: u64, hex: bool, fill: bool) -> io::Result<Job> {
        let mut s = dest.clone().into_os_string();
        s.push(".qdhex.tmp");
        let tmp = PathBuf::from(s);
        let out = Some(File::create(&tmp)?);
        Ok(Job { kind, src: t.path.clone(), dest, tmp, out, start, pos: start, end, hex, fill, bad: 0, first_bad: 0, t0: Instant::now() })
    }
    // true = đã ghi xong và đóng file tạm
    pub(crate) fn step(&mut self, t: &Tab) -> io::Result<bool> {
        let t0 = Instant::now();
        let mut text = vec![];
        while self.pos < self.end && t0.elapsed() < SLICE {
            let n = (self.end - self.pos).min(BLK) as usize;
            let (mut b, _, e) = t.chunk2(self.pos, n, false);
            if let Some(e) = e {
                if !self.fill {
                    return Err(io::Error::other(format!("read error near 0x{:X}: {e}", self.pos)));
                }
                self.salvage(t, &mut b);
            }
            let Some(out) = &mut self.out else { break };
            if self.hex {
                to_hex(&b, &mut text);
                out.write_all(&text)?;
            } else {
                out.write_all(&b)?;
            }
            self.pos += n as u64;
        }
        let done = self.pos >= self.end;
        if done {
            self.out = None;
        }
        Ok(done)
    }
    // khối có lỗi đọc: đọc lại từng sector, sector hỏng điền 00
    fn salvage(&mut self, t: &Tab, b: &mut [u8]) {
        let ss = t.al.max(512);
        let mut k = 0;
        while k < b.len() {
            let o = self.pos + k as u64;
            let m = ((ss - o % ss) as usize).min(b.len() - k);
            let (s, _, e) = t.chunk2(o, m, false);
            if e.is_some() {
                if self.bad == 0 {
                    self.first_bad = o;
                }
                self.bad += 1;
                b[k..k + m].fill(0);
            } else {
                b[k..k + m].copy_from_slice(&s);
            }
            k += m;
        }
    }
    // (đã xử lý, tổng, byte/giây)
    pub(crate) fn progress(&self) -> (u64, u64, f64) {
        let done = self.pos - self.start;
        (done, self.end - self.start, done as f64 / self.t0.elapsed().as_secs_f64().max(1e-3))
    }
}

// huỷ hoặc lỗi thì xoá file tạm; ghi xong thì file đã được đổi tên nên không còn gì để xoá
impl Drop for Job {
    fn drop(&mut self) {
        self.out = None;
        let _ = fs::remove_file(&self.tmp);
    }
}

// "DE AD BE EF ...", 16 byte mỗi dòng
fn to_hex(b: &[u8], out: &mut Vec<u8>) {
    const H: &[u8; 16] = b"0123456789ABCDEF";
    out.clear();
    out.reserve(b.len() * 3);
    for line in b.chunks(16) {
        for &x in line {
            out.extend_from_slice(&[H[(x >> 4) as usize], H[(x & 15) as usize], b' ']);
        }
        if let Some(c) = out.last_mut() {
            *c = b'\n';
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut j: Job, t: &Tab) -> Job {
        while !j.step(t).unwrap() {}
        j
    }

    #[test]
    fn export_and_save() {
        let d = std::env::temp_dir().join(format!("qdhex-test-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        let (src, out) = (d.join("a.bin"), d.join("o.bin"));
        let data: Vec<u8> = (0..700_000u32).map(|i| i as u8).collect();
        fs::write(&src, &data).unwrap();
        let mut t = Tab::open(src.clone()).unwrap();
        t.rw = true;

        let j = run(Job::new(&t, JobKind::Export, out.clone(), 1, 18, true, false).unwrap(), &t);
        assert_eq!(fs::read_to_string(&j.tmp).unwrap(), "01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F 10\n11\n");
        let tmp = j.tmp.clone();
        drop(j); // huỷ: file tạm phải bị xoá, không tạo file đích
        assert!(!tmp.exists() && !out.exists());

        (t.anc, t.sel) = (10, 300_009);
        t.delete(false);
        assert!(t.needs_rewrite());
        let j = run(Job::new(&t, JobKind::Save, src.clone(), 0, t.len, false, false).unwrap(), &t);
        t.commit_save(&j.tmp).unwrap();
        let want = [&data[..10], &data[300_010..]].concat();
        assert_eq!(fs::read(&src).unwrap(), want);
        assert_eq!(fs::read(d.join("a.bin.bak")).unwrap(), data);
        assert!(!t.dirty() && t.len == want.len() as u64);
        fs::remove_dir_all(&d).unwrap();
    }
}
