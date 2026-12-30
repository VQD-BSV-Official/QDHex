// dữ liệu và logic của trình soạn thảo hex; không vẽ giao diện
mod compare;
pub(crate) mod disk;
mod edit;
mod find;
mod job;
mod mark;
mod recent;
mod tab;

pub(crate) use compare::{Cmp, Kind, MAXREG};
pub(crate) use edit::{Dels, Op, Seg, Src};
pub(crate) use find::{FindDlg, FindRes};
pub(crate) use tab::Tab;
pub(crate) use job::{Job, JobKind};
pub(crate) use recent::Recent;
