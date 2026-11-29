//! TLS 解析在隔离的 HAProxy 容器，连接器只转密文，核心仅接受入口专用网络的 HTTP。

/// 主 compose 的生成：挂载、网络、环境与解析器。
mod compose;
/// 连接器配置：有家名服务写 frpc，否则写路由器转发的 HAProxy 配置。
mod connector;
/// 入口目录里文件的落盘：单文件挂载保住 inode，内容没变就不动文件。
mod files;
/// 一轮要写的入口配置和它按模型的重写。
mod model;
/// 入口目录的属主和权限。
mod permissions;
/// 一次入口配置变更的旧内容，写失败时逐个恢复。
mod snapshot;
#[cfg(test)]
mod tests;
/// 按设置写入口和连接器配置。
mod write;

pub use compose::render;
pub use model::{Config, write_model};
pub use permissions::prepare_permissions;
pub(crate) use snapshot::ModelSnapshot;
pub use write::{sync, write};

/// 入口和连接器的镜像。3.2.8-alpine 的构建开了 pthread 模拟，`-S` 打 Usage，所以用 3.4-alpine。
/// `scripts/mirror-test-images.sh` 从这里的字面量取测试镜像；测试直接用这个常量，不再抄一份。
pub const HAPROXY_IMAGE: &str =
    "haproxy:3.4-alpine@sha256:8aa6458a9d22a8364a2d2ee9ce93de0cc4a2789e3cf63f0b44adc972863724d7";

/// 连接器的固定配置：路由器把公网端口转到宿主，连接器在宿主上收、带 PROXY 头交给入口。
pub const CONNECTOR_CONFIG: &str = "global\n  maxconn 1024\ndefaults\n  mode tcp\n  timeout connect 5s\n  timeout client 60s\n  timeout server 60s\nfrontend public\n  bind :8443\n  default_backend entry\nbackend entry\n  server entry entry-edge.wonton.internal:8443 send-proxy-v2\n";
