//! 安装入口：解析安装目录之外的输入，按顺序生成密钥、Tuwunel 的配置和 compose 文件。

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, anyhow};
use wonton_tunnel::relays::RelayTable;

use super::files::{write_file, write_private};
use super::keys::{kept_or_created, matrix_key};
use super::name::{server_name, validate_server_name};
use super::tuwunel::{fed_files, legacy_window, tuwunel_config};
use super::{CLI, COMPOSE, Report};

/// 安装目录之外的输入（数据目录、镜像）由调用方给：CLI 传环境里的，测试传临时的。
pub fn init(dir: &Path, requested: Option<&str>) -> anyhow::Result<Report> {
    let data_dir = std::env::var_os("WONTON_DATA_DIR").map(PathBuf::from);
    let image = std::env::var("WONTON_CORE_IMAGE").ok();
    init_with(dir, requested, data_dir.as_deref(), image.as_deref())
}

pub(crate) fn init_with(
    dir: &Path,
    requested: Option<&str>,
    data_dir: Option<&Path>,
    image: Option<&str>,
) -> anyhow::Result<Report> {
    // 一键升级在容器里跑 init，没有调用方的环境变量：数据目录和镜像从安装目录的 `.env` 里读。
    let data_dir = data_dir
        .map(Path::to_path_buf)
        .or_else(|| saved(dir, "WONTON_DATA_DIR").map(PathBuf::from));
    let image = image
        .map(str::to_owned)
        .or_else(|| saved(dir, "WONTON_CORE_IMAGE"));
    let (data_dir, image) = (data_dir.as_deref(), image.as_deref());
    if let Some(name) = requested {
        validate_server_name(name)?;
    }
    // 安装脚本把主人的中继表传进来（ADR-0048），不合法时当场报错，不用等核心容器反复重启。
    if let Some(text) = std::env::var("WONTON_RELAYS")
        .ok()
        .filter(|value| !value.is_empty())
    {
        RelayTable::parse(&text).map_err(|reason| anyhow!("WONTON_RELAYS 不合法：{reason}"))?;
    }
    let secrets = dir.join("secrets");
    fs::create_dir_all(&secrets).with_context(|| format!("建立 {}", secrets.display()))?;
    fs::set_permissions(&secrets, fs::Permissions::from_mode(0o700))
        .with_context(|| format!("设置 {} 的权限", secrets.display()))?;
    // Tuwunel 只挂这个子目录：同目录下的 `matrix-jwt.pem`、`hydra-secret` 是核心和 Hydra 的东西，
    // 联邦容器读不到才对（ADR-0051）。
    let tuwenel = secrets.join("tuwunel");
    fs::create_dir_all(&tuwenel).with_context(|| format!("建立 {}", tuwenel.display()))?;
    fs::set_permissions(&tuwenel, fs::Permissions::from_mode(0o700))
        .with_context(|| format!("设置 {} 的权限", tuwenel.display()))?;
    let mut report = Report::default();

    let key_path = secrets.join("matrix-jwt.pem");
    let public_key = matrix_key(&key_path, &mut report)?;
    let registration = kept_or_created(&secrets.join("matrix-registration-secret"), &mut report)?;
    let hydra = kept_or_created(&secrets.join("hydra-secret"), &mut report)?;
    write_private(
        &secrets.join("hydra.env"),
        &format!("SECRETS_SYSTEM={hydra}\n"),
    )?;

    // 有没有入口设置决定 Tuwunel 听哪个端口、compose 里联邦流投到哪，所以先读。
    let settings = crate::entry_settings::EntrySettings::load(dir)?;
    let config = tuwenel.join("tuwunel.toml");
    let server_name = server_name(&secrets, &config, requested, &mut report)?;
    // 配对联邦的证书材料（ADR-0112）：每台都生成，Tuwunel 按信任文件验证核心。
    crate::peer_tls::ensure(&secrets, &server_name, image, &mut report)?;
    write_private(
        &config,
        &tuwunel_config(
            &server_name,
            &registration,
            &public_key,
            settings.is_some(),
            legacy_window(data_dir)?,
        ),
    )?;
    fed_files(&tuwenel, &server_name, &mut report)?;
    // 这份 PR 之前配置和名单在 `secrets/` 根和 `fed/` 下；现在都不挂了，删掉免得两处内容分叉。
    for stale in [secrets.join("tuwunel.toml"), dir.join("fed/config.toml")] {
        match fs::remove_file(&stale) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).with_context(|| format!("删除 {}", stale.display())),
        }
    }
    write_private(
        &dir.join("compose.yaml"),
        &crate::entry_compose::render(COMPOSE, settings.as_ref(), dir)?,
    )?;
    write_file(&dir.join("wonton"), CLI, 0o755)?;
    Ok(report)
}

/// 安装目录 `.env` 里记下的值：一键升级在容器里跑 init，没有调用方的环境变量。
fn saved(dir: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(dir.join(".env")).ok()?;
    let prefix = format!("{key}=");
    text.lines()
        .find_map(|line| line.strip_prefix(&prefix).map(str::to_owned))
        .filter(|value| !value.is_empty())
}
