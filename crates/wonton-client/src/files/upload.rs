//! 上传（tus 1.0，ADR-0020）。创建后先把编号写盘，再一次 PATCH 传完剩下的；断了问核心传到哪了接着传。最后一个 PATCH 回 204 才算文件
//! 可用，回答丢了就靠 `HEAD`：传完的 `Upload-Offset` 等于总长。

mod abort;
mod create;
mod deliver;
mod offset;
mod open;
mod run;
mod send;

pub(super) use abort::abort;
pub(super) use run::run;
