//! `MatrixSession` 的建房、邀请和读令牌：测试里造房间和诊断用。

use crate::{MatrixSession, Result};

/// 本会话当前生效的令牌：（访问令牌，刷新令牌）。刷新令牌登录时申请过才有；停用后旧会话
/// 还能建房间时，诊断用这对旧令牌裸打 whoami/refresh，看服务器当时认不认。
impl MatrixSession {
    pub fn tokens(&self) -> Option<(String, Option<String>)> {
        self.client
            .session_tokens()
            .map(|tokens| (tokens.access_token, tokens.refresh_token))
    }

    /// 建一个不加密的群聊（`private_chat` 预设）并邀请 `peer`：和私聊不同，被邀请的人加入后是普通成员（power level 0），
    /// 撤回不了别人的消息。
    pub async fn create_group_room(
        &self,
        name: &str,
        peer: &matrix_sdk::ruma::UserId,
    ) -> Result<matrix_sdk::ruma::OwnedRoomId> {
        use matrix_sdk::ruma::api::client::room::create_room::v3::{Request, RoomPreset};
        let mut request = Request::new();
        request.name = Some(name.to_owned());
        request.invite = vec![peer.to_owned()];
        request.preset = Some(RoomPreset::PrivateChat);
        let room = self.client.create_room(request).await?;
        Ok(room.room_id().to_owned())
    }

    /// 建一个不加密的群聊，先不邀请人：要在邀请同步到手机之前挂上改写时，建房和邀请得分两步。
    pub async fn create_empty_group_room(
        &self,
        name: &str,
    ) -> Result<matrix_sdk::ruma::OwnedRoomId> {
        use matrix_sdk::ruma::api::client::room::create_room::v3::{Request, RoomPreset};
        let mut request = Request::new();
        request.name = Some(name.to_owned());
        request.preset = Some(RoomPreset::PrivateChat);
        let room = self.client.create_room(request).await?;
        Ok(room.room_id().to_owned())
    }

    /// 邀请一个人进已加入的房间。
    pub async fn invite_user(
        &self,
        room_id: &matrix_sdk::ruma::RoomId,
        peer: &matrix_sdk::ruma::UserId,
    ) -> Result<()> {
        let room = self
            .client
            .get_room(room_id)
            .ok_or_else(|| crate::Error::InvalidInput("房间没在列表里".to_owned()))?;
        room.invite_user_by_id(peer).await?;
        Ok(())
    }
}
