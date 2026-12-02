//! 起 tusd、建 home、接一部手机：测试的整套现场。

use super::*;

pub(in crate::gateway) struct Setup {
    pub(in crate::gateway) home: Home,
    pub(in crate::gateway) phone: Phone,
    pub(in crate::gateway) tusd: Tusd,
    /// 守卫活到测试结束，tusd 容器随它回收。
    _names: Names,
    _entry: TunnelEntry,
}

pub(in crate::gateway) async fn setup() -> Setup {
    let mut names = Names::new();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let gateway_port = listener.local_addr().unwrap().port();
    let f = Fixture::new();
    let tusd = start_tusd(&f.uploads_dir(), gateway_port, &mut names).await;
    let home = home_at(f, Some(format!("127.0.0.1:{}", tusd.port))).await;
    let (entry, phone) = connect_phone(&home, listener).await;
    Setup {
        home,
        phone,
        tusd,
        _names: names,
        _entry: entry,
    }
}

pub(in crate::gateway) async fn connect_phone(
    home: &Home,
    listener: TcpListener,
) -> (TunnelEntry, Phone) {
    let app = home.app.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    let key = SecretKey::generate();
    home.tunnel.devices.add(key.public(), None).unwrap();
    let entry = TunnelEntry::spawn(&home.tunnel, home.app.clone());
    let phone = Phone::connect(key, &home.tunnel).await;
    (entry, phone)
}

impl Setup {
    pub(in crate::gateway) fn tus(
        &self,
        method: Method,
        path: &str,
    ) -> hyper::http::request::Builder {
        self.phone
            .request(method, CORE, path)
            .header("x-wonton-files", "1")
            .header("tus-resumable", "1.0.0")
    }

    pub(in crate::gateway) async fn send(&self, request: hyper::Request<Body>) -> Answer {
        let response = self.phone.http().send(request).await.unwrap();
        Answer::read(response).await
    }

    pub(in crate::gateway) async fn call(&self, method: Method, path: &str) -> Answer {
        self.send(self.tus(method, path).body(Body::empty()).unwrap())
            .await
    }

    /// 创建上传，返回编号。文件名 `a.bin`（base64 是 `YS5iaW4=`）。
    pub(in crate::gateway) async fn create(&self, size: u64) -> FileId {
        let request = self
            .tus(Method::POST, "/_wonton/files/uploads/")
            .header("upload-length", size.to_string())
            .header("upload-metadata", "filename YS5iaW4=")
            .body(Body::empty())
            .unwrap();
        let created = self.send(request).await;
        assert_eq!(
            created.status,
            StatusCode::CREATED,
            "the core answered {}: {}\nx-wonton-error: {} x-wonton-tunnel-error: {}\n{}",
            created.status,
            String::from_utf8_lossy(&created.body),
            created.header("x-wonton-error"),
            created.header("x-wonton-tunnel-error"),
            self.tusd.logs().unwrap_or_default()
        );
        let location = created.header("location");
        let id = location
            .rsplit_once("/_wonton/files/uploads/")
            .expect("Location 对得上网关的路径")
            .1;
        assert!(
            location.contains(CORE),
            "Location 用的是网关的地址：{location}"
        );
        id.parse().expect("编号是核心发的")
    }

    /// 上一个 PATCH 还没放开 tusd 的锁时 HEAD 要等。
    pub(in crate::gateway) async fn offset(&self, path: &str) -> u64 {
        for _ in 0..200 {
            let answer = self.call(Method::HEAD, path).await;
            if answer.status == StatusCode::OK {
                return answer.offset();
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("问不到进度：{}", self.tusd.logs().unwrap_or_default());
    }
}
