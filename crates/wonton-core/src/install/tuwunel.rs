//! Tuwunel 的配置和联邦名单：配置每次按当前版本重写，名单只在还没有时建。

use std::collections::BTreeSet;
use std::path::Path;

use super::Report;
use super::files::write_private;
use crate::matrix::federation_config;

/// 证书校验按安装时定下的模式选择；配对目标和黑名单在第二份配置里热加载。
///
/// `entry` 是安装时有没有入口设置。有入口时公网联邦由入口容器的配对前端（8449）用有效证书终结，Tuwunel 只有
/// 明文 8008；没有入口时公网联邦关着，Tuwunel 保留内部 8448 让 iroh 投进来的流有监听可落（核心的投放地址是
/// `tuwunel.wonton.internal:8448`）。两种模式下过程都一样：核心在隧道两端终结 TLS，Tuwunel 只和核心说话，
/// 按 `SSL_CERT_FILE`（系统根加本机 CA）验证核心（ADR-0112）。
///
/// `window` 是升级前就有配对、还没钉住证书时的放宽窗口（ADR-0112 §5b）：老对端还在自签，钉齐后由核心关掉。
pub(super) fn tuwunel_config(
    server_name: &str,
    registration_secret: &str,
    public_key: &str,
    entry: bool,
    window: bool,
) -> String {
    let ports = if federation_config::is_private(server_name) || !entry {
        "[8008, 8448]"
    } else {
        "8008"
    };
    format!(
        r#"# 由 wonton-core init 生成，升级时按新版本重写；改了会被覆盖。
[global]
server_name = "{server_name}"
database_path = "/var/lib/tuwunel"
address = "0.0.0.0"
# 公网 8448 不发布：有入口时 TLS 在隔离入口容器里终止，只有内部 8008；没有入口时 8448 只等 iroh 投进来的流。
port = {ports}
allow_federation = true
trusted_servers = []
# 配对代理是内部地址；公开直连的目的地仍由 Matrix 认证。
ip_range_denylist = []
# 账号只由核心签发：设备和 Bot 用 JWT 登录，首次登录自动建号。不开放注册，也不接受密码登录。
allow_registration = false
login_with_password = false
new_user_displayname_suffix = ""
# 核心用它注册自己的管理账号（Synapse 兼容的管理接口）。
registration_shared_secret = "{registration_secret}"
# 服务器建 `#admins:<server>` 管理房间；核心的热加载在房间里发 `!admin server reload-config`（ADR-0116）。
# 2.0 的分组名是 [global.admin.room] create，扁平键名仍兼容。
create_admin_room = true
# 老对端还在自签、还没钉住时留窗口（ADR-0112 §5b）；钉齐、窗口到期由核心关掉。
allow_invalid_tls_certificates = {window}

[global.jwt]
enable = true
# 核心持有 Ed25519 私钥，Tuwunel 只拿公钥验签。
format = "EDDSA"
algorithm = "EdDSA"
require_exp = true
# 用户由核心签的 JWT 第一次登录时建（核心没有单独的建号调用）；写明而不靠 Tuwunel 的默认值。
register_user = true
issuer = ["wonton-core"]
audience = ["tuwunel"]
key = """
{public_key}"""

"#
    )
}

/// 升级前就有、还没钉住证书的配对（ADR-0112 §5b）：有这类记录、且窗口没过期时先把 `allow_invalid` 留着。
///
/// 记录在数据目录的 `core/peers.json`。读不出、读不懂时按失败停下：窗口该不该开是安全取舍，不猜。
/// 运行期由 [`crate::matrix::FederationConfig`] 按同一判据（[`crate::peer_window`]）关掉。
pub(super) fn legacy_window(data_dir: Option<&Path>) -> anyhow::Result<bool> {
    Ok(crate::peer_window::window_state(data_dir, crate::build_info::version())?.needed)
}

/// 联邦名单的初值（`secrets/tuwunel/wonton-fed.toml`，ADR-0050）。只在还没有时创建：第一次
/// `docker compose up` 把它挂进 Tuwunel 需要文件已经存在，之后的内容由核心运行时原地重写（不换 inode——
/// 容器可能还开着旧文件）。
pub(super) fn fed_files(
    tuwenel: &Path,
    server_name: &str,
    report: &mut Report,
) -> anyhow::Result<()> {
    let path = tuwenel.join("wonton-fed.toml");
    if path.exists() {
        report.kept.push(path);
        return Ok(());
    }
    write_private(
        &path,
        &federation_config::config_toml(server_name, &BTreeSet::new(), &BTreeSet::new()),
    )?;
    report.created.push(path);
    Ok(())
}
