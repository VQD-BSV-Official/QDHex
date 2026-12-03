// dữ liệu và logic của trình soạn thảo hex; không vẽ giao diện
pub(crate) mod disk;
mod edit;
mod find;
mod tab;

pub(crate) use edit::{Dels, Op, Seg, Src};
pub(crate) use find::{FindDlg, FindRes};
pub(crate) use tab::Tab;
