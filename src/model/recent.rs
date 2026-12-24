// danh sách file đã mở gần đây, mới nhất đứng đầu; lưu cùng cài đặt của eframe
use std::path::{Path, PathBuf};

const MAX: usize = 5; // số file không ghim được giữ lại

pub(crate) struct Item {
    pub(crate) path: PathBuf,
    pub(crate) off: u64, // con trỏ lúc đóng, mở lại thì về đúng chỗ
    pub(crate) pin: bool,
}

#[derive(Default)]
pub(crate) struct Recent(pub(crate) Vec<Item>);

impl Recent {
    // đưa file lên đầu (giữ ghim và offset cũ), trả về offset đã nhớ
    pub(crate) fn touch(&mut self, p: &Path) -> u64 {
        let it = match self.0.iter().position(|i| i.path == p) {
            Some(k) => self.0.remove(k),
            None => Item { path: p.to_path_buf(), off: 0, pin: false },
        };
        let off = it.off;
        self.0.insert(0, it);
        self.trim();
        off
    }

    fn trim(&mut self) {
        let mut n = 0;
        self.0.retain(|i| {
            i.pin || {
                n += 1;
                n <= MAX
            }
        });
    }

    pub(crate) fn set_off(&mut self, p: &Path, off: u64) {
        if let Some(i) = self.0.iter_mut().find(|i| i.path == p) {
            i.off = off;
        }
    }

    // mỗi file một dòng: ghim \t offset \t đường dẫn
    pub(crate) fn to_text(&self) -> String {
        self.0.iter().map(|i| format!("{}\t{}\t{}\n", i.pin as u8, i.off, i.path.display())).collect()
    }

    pub(crate) fn from_text(s: &str) -> Recent {
        let mut r = Recent(
            s.lines()
                .filter_map(|l| {
                    let mut f = l.splitn(3, '\t');
                    let (pin, off, path) = (f.next()? == "1", f.next()?.parse().ok()?, f.next()?);
                    Some(Item { path: path.into(), off, pin })
                })
                .collect(),
        );
        r.trim(); // danh sách lưu từ trước có thể dài hơn MAX
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_pin_limit_roundtrip() {
        let mut r = Recent::default();
        r.touch(Path::new("keep"));
        r.0[0].pin = true;
        r.set_off(Path::new("keep"), 42);
        for i in 0..20 {
            r.touch(Path::new(&format!("f{i}")));
        }
        assert_eq!(r.0.len(), MAX + 1); // file ghim không tính vào giới hạn
        let mut r = Recent::from_text(&r.to_text());
        assert_eq!(r.touch(Path::new("keep")), 42);
        assert!(r.0[0].pin && r.0[1].path == Path::new("f19"));
    }
}
