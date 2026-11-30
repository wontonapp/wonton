//! 建会话的三条路：JWT 登录、访问令牌恢复、存下来的登录状态恢复。

use matrix_sdk::{
    SessionMeta, SessionTokens, authentication::matrix::MatrixSession as SdkSession,
    ruma::serde::JsonObject, sliding_sync::VersionBuilder, store::RoomLoadSettings,
};

use super::access_token::access_token_identity;
use super::client::build_client;
use super::store::reconcile_store;
use super::{MatrixSession, SavedSession, SessionConfig};
use crate::{Error, Result};

/// Tuwunel 的 JWT 登录类型。
const JWT_LOGIN_TYPE: &str = "org.matrix.login.jwt";

impl MatrixSession {
    /// 用核心签发的 JWT 登录，在服务器上新建一个设备。
    ///
    /// 账号在首次登录时由 Tuwunel 自动创建。登录时申请刷新令牌：访问令牌按服务器的
    /// `access_token_ttl` 过期，SDK 遇到过期会自动换新，并发出 [`SessionEvent::TokensRefreshed`]。
    pub async fn login_with_jwt(config: &SessionConfig, jwt: &str) -> Result<Self> {
        let (client, lease) = build_client(config, VersionBuilder::DiscoverNative).await?;
        let data = JsonObject::from_iter([("token".to_owned(), jwt.into())]);
        let response = client
            .matrix_auth()
            .login_custom(JWT_LOGIN_TYPE, data)
            .map_err(|error| Error::InvalidInput(error.to_string()))?
            .initial_device_display_name(&config.device_name)
            .request_refresh_token()
            .await
            // Tuwunel 拒绝 JWT（过期、签发方不对、伪造）回 403 `M_FORBIDDEN`：登录被拒说的是身份。
            .map_err(|error| Error::from(error).into_unauthorized())?;
        Self::with_client(client, lease, response.user_id, response.device_id, config).await
    }

    /// 用核心交给 Bot 的访问令牌恢复设备；令牌只用于本次进程，不写进 Matrix 状态库。
    ///
    /// 先通过 `whoami` 得到令牌绑定的用户和设备，再把完整会话交给 SDK 恢复加密存储。重装插件时 Bot 会换一个
    /// 设备，旧设备的加密存储不能直接套给新设备；设备变了就丢掉旧存储，从新设备重新开始。
    pub async fn login_with_access_token(config: &SessionConfig, token: &str) -> Result<Self> {
        if token.trim().is_empty() {
            return Err(Error::InvalidInput("Matrix 访问令牌为空".to_owned()));
        }
        let (user_id, device_id) = access_token_identity(config, token).await?;
        let marker = reconcile_store(config, &device_id).await?;
        let (client, lease) = build_client(config, VersionBuilder::DiscoverNative).await?;
        client
            .matrix_auth()
            .restore_session(
                SdkSession {
                    meta: SessionMeta {
                        user_id: user_id.clone(),
                        device_id: device_id.clone(),
                    },
                    tokens: SessionTokens {
                        access_token: token.to_owned(),
                        refresh_token: None,
                    },
                },
                RoomLoadSettings::default(),
            )
            .await
            .map_err(|error| Error::Upstream(format!("恢复 Matrix 会话失败：{error}")))?;
        let session = Self::with_client(client, lease, user_id, device_id.clone(), config).await?;
        if let Some(marker) = marker {
            tokio::fs::write(&marker, device_id.as_str())
                .await
                .map_err(|error| Error::Upstream(format!("保存 Matrix 设备标记失败：{error}")))?;
        }
        Ok(session)
    }

    /// 用存下来的登录状态恢复会话，不经服务器登录。
    ///
    /// 用 SQLite 存储时要传登录时的同一个目录：设备密钥、交叉签名和密钥备份都在里面。令牌已经失效的话，
    /// 恢复本身照样成功，第一次请求时才报错，并发出 [`SessionEvent::TokenRejected`]。
    pub async fn restore(config: &SessionConfig, saved: SavedSession) -> Result<Self> {
        // 不查服务器版本：冷启动没网也要能打开本地的房间和消息。登录时已经查过这台服务器。
        let (client, lease) = build_client(config, VersionBuilder::Native).await?;
        let user_id = saved.user_id().to_owned();
        let device_id = saved.device_id().to_owned();
        saved.restore_into(&client).await?;
        Self::with_client(client, lease, user_id, device_id, config).await
    }
}
