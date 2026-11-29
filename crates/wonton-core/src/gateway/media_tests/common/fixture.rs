//! 进程内网关夹具：配对设备、假提供方目录和收发请求的帮手。

use super::*;

pub(in crate::gateway) const PROVIDER: &str = "app.example.media";

pub(in crate::gateway) struct Fixture {
    _dir: tempfile::TempDir,
    pub(in crate::gateway) peer: TunnelPeer,
    pub(in crate::gateway) gateway: Arc<Gateway>,
    pub(in crate::gateway) media: Arc<Media>,
    pub(in crate::gateway) app: Router,
    seen: Seen,
    pub(in crate::gateway) uploads: Shared,
    _served: Served,
    /// 另外挂上的提供方，按挂上的顺序。
    others: Vec<(Seen, Served)>,
}

pub(in crate::gateway) async fn fixture() -> Fixture {
    fixture_with(Vec::new()).await
}

/// 除了 [`PROVIDER`]，再挂几家假提供方。
pub(in crate::gateway) async fn fixture_with(extra: Vec<(Candidate, Router)>) -> Fixture {
    let uploads = Shared::default();
    let (endpoint, seen, served) = serve(provider(uploads.clone())).await;
    let dir = tempfile::TempDir::new().unwrap();
    let paired = paired_gateway(dir.path()).await;
    let mut entries = vec![(
        candidate(
            PROVIDER,
            &[
                MediaOperation::Upload,
                MediaOperation::Download,
                MediaOperation::Playback,
                MediaOperation::List,
                serde_json::from_value(json!("catalog")).unwrap(),
            ],
            &[MediaKind::Photo, MediaKind::Video],
        ),
        endpoint,
    )];
    let mut others = Vec::new();
    for (candidate, router) in extra {
        let (endpoint, seen, served) = serve(router).await;
        entries.push((candidate, endpoint));
        others.push((seen, served));
    }
    let (directory, _) = FakeDirectory::new(entries);
    let media = Arc::new(
        Media::with_directory(
            &dir.path().join("media"),
            Arc::new(directory),
            crate::http::HttpClient::new(),
        )
        .unwrap(),
    );
    let gateway = Arc::new(paired.gateway.with_media(Some(media.clone())));
    let app = router(gateway.clone());
    Fixture {
        _dir: dir,
        peer: paired.device,
        gateway,
        media,
        app,
        seen,
        uploads,
        _served: served,
        others,
    }
}

impl Fixture {
    pub(in crate::gateway) fn device(&self) -> String {
        crate::files::device_label(&self.peer.0)
    }

    pub(in crate::gateway) async fn send(
        &self,
        method: Method,
        path: &str,
        headers: &[(&str, String)],
        body: Body,
    ) -> (StatusCode, HeaderMap, Vec<u8>) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, format!("{CORE}:18480"))
            .header(WONTON_DEVICE_HEADER, self.device())
            .extension(self.peer);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let response = tower::ServiceExt::oneshot(self.app.clone(), request.body(body).unwrap())
            .await
            .unwrap();
        let (status, headers) = (response.status(), response.headers().clone());
        let body = http_body_util::BodyExt::collect(response.into_body())
            .await
            .unwrap()
            .to_bytes()
            .to_vec();
        (status, headers, body)
    }

    pub(in crate::gateway) async fn json(
        &self,
        method: Method,
        path: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let (status, _, bytes) = self
            .send(
                method,
                path,
                &[("content-type", "application/json".into())],
                Body::from(body.to_string()),
            )
            .await;
        let value = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).unwrap()
        };
        (status, value)
    }

    pub(in crate::gateway) async fn upload_task(&self, path: &str) -> String {
        let (status, task) = self
            .json(
                Method::POST,
                "/_wonton/api/media/tasks",
                json!({
                    "kind": "upload", "person": "", "device": "",
                    "target": {"kind": "upload", "value": [{
                        "item_id": "i1", "path": path, "size": 10, "checksum": null,
                        "taken_at": null, "state": {"state": "queued"}, "upload_offset": 0,
                    }]},
                    "options": {"wifi_only": false, "charging_only": false, "max_bitrate": null,
                                "albums": [], "force_now": false},
                }),
            )
            .await;
        assert_eq!(status, StatusCode::CREATED, "{task}");
        task["id"].as_str().unwrap().to_owned()
    }

    pub(in crate::gateway) async fn patch(
        &self,
        task: &str,
        range: &str,
        bytes: &'static [u8],
    ) -> (StatusCode, Value) {
        let path = task_upload_path(task.parse().unwrap(), "i1");
        let (status, _, body) = self
            .send(
                Method::PATCH,
                &path,
                &[("content-range", range.into())],
                Body::from(bytes),
            )
            .await;
        (status, serde_json::from_slice(&body).unwrap())
    }

    pub(in crate::gateway) async fn start_session(&self) -> (PlaybackSessionId, Value) {
        self.start_session_of("v1").await
    }

    pub(in crate::gateway) async fn start_session_of(
        &self,
        item: &str,
    ) -> (PlaybackSessionId, Value) {
        let f = self;
        let (status, session) = f
        .json(
            Method::POST,
            "/_wonton/api/media/sessions",
            json!({
                "position_ms": 0, "audio": null, "subtitle": null, "device": "", "person": "",
                "item": {"id": item, "kind": "video", "title": "海边", "artist": null,
                         "album": null, "artwork_url": null, "duration_ms": 10000, "series": null,
                         "index": null, "played": false, "starred": false},
                "profile": {"direct_play": ["video/mp4"], "max_bitrate": 8000000, "hdr": false,
                            "container": ["mp4"]},
            }),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{session}");
        (session["id"].as_str().unwrap().parse().unwrap(), session)
    }

    pub(in crate::gateway) fn hits(&self, prefix: &str) -> usize {
        count(&self.seen, prefix)
    }

    /// 第 `index` 家另外挂上的提供方收到几个以 `prefix` 开头的请求。
    pub(in crate::gateway) fn other_hits(&self, index: usize, prefix: &str) -> usize {
        count(&self.others[index].0, prefix)
    }
}

fn count(seen: &Seen, prefix: &str) -> usize {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|(target, _, _)| target.starts_with(prefix))
        .count()
}
