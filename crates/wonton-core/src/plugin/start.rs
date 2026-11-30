//! 启动现存的常驻容器，不重建配置、不重跑已完成的一次性服务。例外：容器不在（被删了、Docker 数据
//! 丢了）就按已安装记录照安装的路径重建再启动（issue #126）；网络不在也照安装的规格重建。

mod entry;
mod existing;
mod journal;
mod resident;
mod settle;

pub(in crate::plugin) use self::settle::{StartSettled, container_gone_after_start_timeout};
