use super::Tab;

impl Tab {
    pub(crate) fn toggle_mark(&mut self) {
        let (lo, hi) = (self.sel.min(self.anc), self.sel.max(self.anc));
        let n = self.marks.len();
        self.marks.retain(|&(a, b)| b < lo || a > hi);
        if n == self.marks.len() && lo < self.len {
            let i = self.marks.partition_point(|m| m.0 < lo);
            self.marks.insert(i, (lo, hi.min(self.len - 1)));
        }
    }
    pub(crate) fn goto_mark(&mut self, a: u64, b: u64) {
        self.select_hit(a, b - a + 1);
        (self.sel, self.anc, self.last_hit) = (a, b, None);
    }
    pub(crate) fn next_mark(&mut self, up: bool) {
        let at = self.sel.min(self.anc);
        let m = if up {
            self.marks.iter().rev().find(|m| m.0 < at).or(self.marks.last())
        } else {
            self.marks.iter().find(|m| m.0 > at).or(self.marks.first())
        };
        if let Some(&(a, b)) = m {
            self.goto_mark(a, b);
        }
    }
}
