//! 按类交给插件宿主设备（ADR-0036）：串口按主人选的设备、USB 按类、硬盘按主人勾选的整盘。
//!
//! 清单只声明要交给哪个服务，具体是哪台主机上的哪个设备由主人在预览里选，记在安装记录里。宿主设备从只读挂载进来的
//! 宿主 `/dev` 里找（见 [`HostDevices`]）；容器里的路径和组从宿主节点读，不写死。
//!
//! 固定的 `/dev/net/tun`、`/dev/fuse` 不走这里：它们在 compose 里直接写（见 [`super::privileges`]）。

pub(super) use self::grant::disk_id;
pub use self::grant::grant;
pub use self::granted::granted;
pub use self::host::HostDevices;
pub use self::model::{Candidate, DeviceGrant, GrantedDevice, Listing, Selection};
pub use self::preview::{apply, blocked, preview_items};
pub use self::problem::{SelectionProblem, problems};
pub use self::record::{missing, present, record};
pub use self::select::{resolve, selection_from_record};
pub use self::validate::validate;

mod grant;
mod granted;
pub mod host;
mod install;
mod model;
mod preview;
mod problem;
mod record;
mod recovery;
mod select;
mod validate;
pub mod watch;
