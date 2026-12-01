//! 登录与会话：用核心签发的 JWT 登录 Tuwunel（ADR-0009），把登录状态存下来，重启后恢复。

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use matrix_sdk::{
    Client,
    ruma::{DeviceId, OwnedDeviceId, OwnedRoomId, OwnedUserId, RoomId, UserId},
};
use matrix_sdk_ui::sync_service::SyncService;
use tokio::{sync::Notify, task::JoinHandle};

use crate::rooms::RoomSubscriptions;
pub use crate::saved::SavedSession;
use crate::{Error, Result, send_queue, store_holder::StoreLease};

mod access_token;
mod client;
mod config;
mod conn_id;
mod events;
mod login;
mod store;

pub(crate) use client::client_builder;
pub use config::{SessionConfig, StoreConfig};
pub use events::SessionEvent;

/// 一个已登录设备的 Matrix 会话。
pub struct MatrixSession {
    pub(crate) client: Client,
    /// 推送取消息时要和它共用加密同步（`NotificationProcessSetup::SingleProcess`）。
    pub(crate) sync: Arc<SyncService>,
    user_id: OwnedUserId,
    device_id: OwnedDeviceId,
    /// 发送出错以后接着发（[`send_queue`](crate::send_queue)），会话释放时停止。
    sending: JoinHandle<()>,
    /// `Arc`：停同步要拿着它，挪到后台时也一样（[`MatrixSession::stop_sync_within`]）。
    pub(crate) subscriptions: Arc<tokio::sync::Mutex<RoomSubscriptions>>,
    pub(crate) verifications: Arc<crate::verification::concurrency::Registry>,
    /// 叫醒等着重开发送队列的任务，见 [`MatrixSession::resume`]。
    pub(crate) resume_sending: Arc<Notify>,
    /// 叫醒等着重启同步的任务，见 [`MatrixSession::resume`]。
    pub(crate) resume_sync: Notify,
    /// 本会话第一次看到每个房间的时刻（Unix 毫秒）。Tuwunel 2.0 的邀请剥离状态不带时间戳，邀请的
    /// 建房时间读不到时用它代替；只用来排序，不持久化，重启后按列表顺序回退。
    invited_seen: std::sync::Mutex<std::collections::BTreeMap<OwnedRoomId, u64>>,
    /// 叫醒房间列表重算一遍：话题回执只改话题的未读，SDK 不当成房间的变化（ADR-0093 §4）。
    pub(crate) rooms_changed: Arc<Notify>,
    /// 这个 Client 在存储锁上的租约（[`StoreLease`]）：活着期间同存储的新 Client 换名字，落了以后下一个接着用这个名字。
    /// 一般和会话同寿；停同步挪到后台时交给后台任务，停完才放（[`MatrixSession::stop_sync_within`]）。
    pub(crate) store_lease: std::sync::Mutex<Option<StoreLease>>,
}

impl Drop for MatrixSession {
    fn drop(&mut self) {
        self.sending.abort();
    }
}

impl MatrixSession {
    async fn with_client(
        client: Client,
        lease: Option<StoreLease>,
        user_id: OwnedUserId,
        device_id: OwnedDeviceId,
        config: &SessionConfig,
    ) -> Result<Self> {
        // 每次实例轮换房间列表的连接号。服务器按（设备，连接号）一条一条地处理 Sliding Sync：重启后沿用
        // 同一个连接号，新请求就排在死掉的那条还没结束的 30 秒长轮询后面，起步干等半分钟；换一个就不排队了。
        // 也不开 `share_pos`：位置按连接号存，轮换后读回来的是两轮前的，服务端早不认，还是要先挂一轮再回
        // `M_UNKNOWN_POS`，不如省掉。
        // 同一个实例内的重启（[`Self::keep_syncing`]）连接号和内存里的 `pos` 都不变。
        let sync = SyncService::builder(client.clone())
            .with_room_list_conn_id(
                conn_id::next_room_list_conn_id(&config.store)
                    .await
                    .to_owned(),
            )
            .with_share_pos(false)
            // 房间列表默认每个房间只带 1 条最新事件（SDK 的 DEFAULT_LIST_TIMELINE_LIMIT）。同步被压住时
            // 一个响应可能横跨好几条消息，只带最新一条就会把窗口里更早的丢掉；服务端位置也已经推过去，
            // 那条再也不补，后台通知照不到。跟房间订阅的默认上限一样放到 20：够覆盖一次正常追赶，
            // 超过 20 条的积压仍会漏通知（打开房间可以往回翻时间线）。
            .with_room_list_timeline_limit(20)
            .build()
            .await
            .map_err(|error| Error::from(&error))?;
        let sync = Arc::new(sync);
        // 上传附件时时间线本地回显带上进度（#92）：开关是 client 级的，每次上传开始时读一次。
        client.send_queue().enable_upload_progress(true);
        let resume_sending = Arc::new(Notify::new());
        let sending = tokio::spawn(send_queue::keep_sending(
            client.clone(),
            resume_sending.clone(),
        ));
        Ok(Self {
            client,
            sync,
            user_id,
            device_id,
            sending,
            resume_sending,
            resume_sync: Notify::new(),
            rooms_changed: Arc::new(Notify::new()),
            subscriptions: Arc::default(),
            verifications: Arc::default(),
            invited_seen: std::sync::Mutex::default(),
            store_lease: std::sync::Mutex::new(lease),
        })
    }

    /// 本会话第一次看到 `room_id` 的时刻；第一次问时记成现在。
    pub(crate) async fn invited_seen_ms(&self, room_id: &RoomId) -> u64 {
        let mut seen = self.invited_seen.lock().expect("invited_seen 锁");
        *seen.entry(room_id.to_owned()).or_insert_with(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64
        })
    }

    /// 当前的登录状态，用来存到本机。访问令牌刷新后（[`SessionEvent::TokensRefreshed`]）要重新取一次存下。
    pub fn saved(&self) -> Option<SavedSession> {
        SavedSession::of(&self.client)
    }

    /// 本设备登录的用户。
    pub fn user_id(&self) -> &UserId {
        &self.user_id
    }

    /// 底层 SDK 客户端：本 crate 的封装之外的操作（如自定义状态事件、账号数据）用它。
    pub fn client(&self) -> &Client {
        &self.client
    }

    /// 本设备在服务器上的 ID，核心吊销设备时用它。
    pub fn device_id(&self) -> &DeviceId {
        &self.device_id
    }

    /// 设置本账号的显示名。核心签发 JWT 登录时自动建的账号没有显示名，别人那里显示的是用户 ID。
    pub async fn set_display_name(&self, name: &str) -> Result<()> {
        self.client.account().set_display_name(Some(name)).await?;
        Ok(())
    }

    /// 退出登录：停止同步，服务器删除这个设备。
    pub async fn logout(self) -> Result<()> {
        self.sync.stop().await;
        self.client.logout().await?;
        Ok(())
    }
}
