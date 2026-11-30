use hyper::{Method, StatusCode};
use wonton_protocol::media::provider::{
    PATH_REVOKE, PlaybackProgress, PlaybackStopped, QueueSnapshot, RevokeRequest, SegmentsPage,
    item_segments_path, playback_progress_path, playback_queue_path, playback_stopped_path,
};
use wonton_protocol::media::{PATH_PLAYBACK, PlaybackPlan, PlaybackRequest, Segment};

use super::Reply;
use super::client::MediaSourceClient;
use super::failure::decode;

impl MediaSourceClient {
    pub(crate) async fn playback(
        &self,
        user: &str,
        request: &PlaybackRequest,
    ) -> Reply<PlaybackPlan> {
        self.json(Method::POST, PATH_PLAYBACK, user, Some(request))
            .await
    }

    pub(crate) async fn progress(
        &self,
        user: &str,
        session: &str,
        progress: &PlaybackProgress,
    ) -> Reply<()> {
        self.empty(
            Method::POST,
            &playback_progress_path(session),
            user,
            progress,
        )
        .await
    }

    // 取消任务时放弃上传、队列推给提供方、片段路由这三处接上之前没有调用点。
    #[allow(dead_code)]
    pub(crate) async fn save_queue(
        &self,
        user: &str,
        session: &str,
        queue: &QueueSnapshot,
    ) -> Reply<()> {
        self.empty(Method::PUT, &playback_queue_path(session), user, queue)
            .await
    }

    pub(crate) async fn stopped(
        &self,
        user: &str,
        session: &str,
        stopped: &PlaybackStopped,
    ) -> Reply<()> {
        self.empty(Method::POST, &playback_stopped_path(session), user, stopped)
            .await
    }

    // 取消任务时放弃上传、队列推给提供方、片段路由这三处接上之前没有调用点。
    #[allow(dead_code)]
    /// 章节、片头片尾；提供方没有（404）就是空的。
    pub(crate) async fn segments(&self, user: &str, item: &str) -> Reply<Vec<Segment>> {
        let raw = self
            .exchange(Method::GET, &item_segments_path(item), user, None)
            .await?;
        if raw.status == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }
        decode::<SegmentsPage>(&raw).map(|page| page.segments)
    }

    /// 让提供方注销这把凭据对应的上游凭据、停掉上游会话。
    pub(crate) async fn revoke(&self, user: &str, name: &str) -> Reply<()> {
        let request = RevokeRequest {
            name: name.to_owned(),
        };
        self.empty(Method::POST, PATH_REVOKE, user, &request).await
    }
}
