//! 各行为子模块共用的假 tusd、设备和已传好数据的待完成上传。

use super::*;

/// 替身：回 tus 的状态码，`Upload-Offset` 是 `offset`，记下最后一次请求的方法和请求头。
#[derive(Clone, Default)]
pub(in crate::gateway) struct FakeTusd {
    pub(in crate::gateway) offset: Arc<AtomicU64>,
    /// 不是 0 就回这个状态码。
    pub(in crate::gateway) status: Arc<AtomicU64>,
    pub(in crate::gateway) seen: Arc<Mutex<Option<(Method, HeaderMap)>>>,
    /// 创建时回的 `Location`。
    pub(in crate::gateway) location: Arc<Mutex<Option<String>>>,
    /// 回答下一个请求之前先做这件事。
    pub(in crate::gateway) before_reply:
        Arc<Mutex<Option<futures_util::future::BoxFuture<'static, ()>>>>,
    /// 收到创建请求时做这件事，给的是网关定的编号：钩子问过核心，写了部分数据。
    pub(in crate::gateway) on_create: Arc<Mutex<Option<OnCreate>>>,
}

pub(in crate::gateway) type OnCreate = Box<dyn FnOnce(FileId) + Send>;

impl FakeTusd {
    async fn start(&self) -> SocketAddr {
        let fake = self.clone();
        let app = Router::new().fallback(move |req: Request| {
            let fake = fake.clone();
            async move {
                *fake.seen.lock().unwrap() = Some((req.method().clone(), req.headers().clone()));
                let on_create = fake.on_create.lock().unwrap().take();
                if let Some(on_create) = on_create
                    && let Some(id) = req.headers().get("x-wonton-upload-id")
                {
                    on_create(id.to_str().unwrap().parse().unwrap());
                }
                let before_reply = fake.before_reply.lock().unwrap().take();
                if let Some(before_reply) = before_reply {
                    before_reply.await;
                }
                let status = match *req.method() {
                    Method::POST => StatusCode::CREATED,
                    Method::HEAD => StatusCode::OK,
                    _ => StatusCode::NO_CONTENT,
                };
                let forced = fake.status.load(Ordering::SeqCst);
                let status = StatusCode::from_u16(forced as u16).unwrap_or(status);
                let offset = fake.offset.load(Ordering::SeqCst);
                let location = fake.location.lock().unwrap().clone().unwrap_or_default();
                (
                    status,
                    [
                        ("upload-offset", offset.to_string()),
                        ("location", location),
                    ],
                )
            }
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        addr
    }

    pub(in crate::gateway) fn header(&self, name: &str) -> Option<String> {
        let seen = self.seen.lock().unwrap();
        let (_, headers) = seen.as_ref()?;
        Some(headers.get(name)?.to_str().unwrap().to_owned())
    }

    pub(in crate::gateway) fn calls(&self) -> Option<Method> {
        self.seen.lock().unwrap().as_ref().map(|(m, _)| m.clone())
    }
}

/// 替身和接着它的网关。
pub(in crate::gateway) async fn home() -> (Home, FakeTusd, SocketAddr) {
    let fake = FakeTusd::default();
    let addr = fake.start().await;
    (home_with(Some(addr.to_string())).await, fake, addr)
}

pub(in crate::gateway) fn hook_body(kind: &str, upload: &Value, device: Option<&str>) -> String {
    let id = crate::files::new_upload_id();
    let header = device.map_or(
        json!({}),
        |device| json!({"X-Wonton-Device": [device], "X-Wonton-Upload-Id": [id]}),
    );
    json!({"Type": kind, "Event": {"Upload": upload, "HTTPRequest": {"Method": "POST", "Header": header}}})
        .to_string()
}

pub(in crate::gateway) fn create_upload(size: u64) -> Value {
    json!({"Size": size, "MetaData": {"filename": "a.txt", "filetype": "text/plain"}})
}

impl Home {
    /// tusd 的地址发来的钩子。
    pub(in crate::gateway) async fn hook(&self, from: SocketAddr, body: String) -> Reply {
        let request = hyper::Request::builder()
            .method(Method::POST)
            .uri("/")
            .header(hyper::header::HOST, format!("{FILE_HOOKS_HOST}:8080"))
            .extension(ConnectInfo(from))
            .body(Body::from(body))
            .unwrap();
        self.send(request).await
    }

    /// 这台测试设备经钩子创建一个上传，数据已经写好 `content`，返回编号。
    pub(in crate::gateway) async fn pending(
        &self,
        tusd: SocketAddr,
        size: u64,
        content: &[u8],
    ) -> FileId {
        let device = self.device.0.to_string();
        self.pending_of(&device, tusd, size, content).await
    }

    pub(in crate::gateway) async fn pending_of(
        &self,
        device: &str,
        tusd: SocketAddr,
        size: u64,
        content: &[u8],
    ) -> FileId {
        let body = hook_body("pre-create", &create_upload(size), Some(device));
        let reply = self.hook(tusd, body).await;
        let id: FileId = reply.json()["ChangeFileInfo"]["ID"]
            .as_str()
            .unwrap()
            .parse()
            .unwrap();
        std::fs::write(self.f.uploads_dir().join(id.as_str()), content).unwrap();
        id
    }

    pub(in crate::gateway) fn tus(&self, method: Method, id: &FileId) -> hyper::Request<Body> {
        self.request(method, &format!("/_wonton/files/uploads/{id}"))
            .header("tus-resumable", "1.0.0")
            .body(Body::empty())
            .unwrap()
    }
}
