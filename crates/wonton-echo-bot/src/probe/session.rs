//! 建客户端、恢复存下的登录或新建一台设备，跑完这次对话后按需退出。

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use matrix_sdk::authentication::matrix::MatrixSession;
use matrix_sdk::ruma::serde::JsonObject;
use matrix_sdk::{AuthSession, Client};

use super::Options;
use super::converse::converse;

pub async fn run(args: &[String]) -> anyhow::Result<()> {
    let options = Options::parse(args)?;
    let mut builder = Client::builder().homeserver_url(&options.homeserver);
    if let Some(proxy) = &options.proxy {
        builder = builder.proxy(proxy);
    }
    let saved = options
        .store
        .as_ref()
        .map(|dir| Path::new(dir).join("session.json"));
    if let Some(dir) = &options.store {
        std::fs::create_dir_all(dir).with_context(|| format!("建探针的存储目录 {dir}"))?;
        builder = builder.sqlite_store(dir, None);
    }
    let client = builder.build().await.context("建 Matrix 客户端")?;
    match saved.as_ref().filter(|path| path.is_file()) {
        Some(path) => {
            // 同一台设备接着用：加密库和登录状态都在，对方的设备表里一直是它，不用重新发现密钥。
            let session: MatrixSession = serde_json::from_str(&std::fs::read_to_string(path)?)
                .context("读不回来存下的登录状态")?;
            client
                .restore_session(session)
                .await
                .context("恢复存下的登录状态")?;
            // 服务器会把不用的设备和令牌清掉：存下的登录状态还在，但它已经不认了。这时用同一台设备重新登录。
            if client.whoami().await.is_err() {
                eprintln!("存下的设备服务器不认了，用同一台重新登录");
                login(&client, &options, saved.as_ref()).await?;
            }
        }
        None => login(&client, &options, saved.as_ref()).await?,
    }
    if options.token_only {
        // 不注销：调用方要拿这个令牌接着调接口。
        let token = client.access_token().context("登录后没有访问令牌")?;
        println!("令牌 {token}");
        return Ok(());
    }
    // 设备刚建好时服务器偶尔还回 404 说它不存在，等它落盘再开始收发（实测 404 出现在登录后几毫秒）。
    tokio::time::sleep(Duration::from_secs(2)).await;
    let result = converse(&client, &options).await;
    if options.store.is_none()
        && let Err(e) = client.matrix_auth().logout().await
    {
        tracing::warn!(error = %e, "冒烟设备退出登录失败");
    }
    result
}

/// 用登录令牌登录；给了 `--device-id` 就固定成那台。存了存储目录时把登录状态写进去，下次接着用同一台。
async fn login(client: &Client, options: &Options, saved: Option<&PathBuf>) -> anyhow::Result<()> {
    let data = JsonObject::from_iter([("token".to_owned(), options.token.clone().into())]);
    let mut request = client
        .matrix_auth()
        .login_custom("org.matrix.login.jwt", data)
        .context("登录请求不对")?
        .initial_device_display_name("Wonton 冒烟");
    if let Some(device_id) = &options.device_id {
        request = request.device_id(device_id);
    }
    request.await.context("用登录令牌登录")?;
    if let (Some(path), Some(AuthSession::Matrix(session))) = (saved, client.session()) {
        std::fs::write(path, serde_json::to_vec(&session)?)
            .with_context(|| format!("存下登录状态 {}", path.display()))?;
    }
    Ok(())
}
