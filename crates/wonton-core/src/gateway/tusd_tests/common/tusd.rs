//! 一次性 tusd 容器：按部署文件起、等它就绪、取它的日志和端口。

use super::*;

/// tusd 退出、容器被 `--rm` 收掉以后，`docker logs` 说的话。
const GONE: [&str; 2] = ["No such container", "can not get logs from container"];

/// 此刻没人监听的端口。号码要交给别人去绑，所以用避开临时端口段的挑法。
pub(in crate::gateway) fn free_port() -> u16 {
    wonton_tunnel::test_support::unused_port()
}

/// 退出时删掉的 tusd 容器：名字由调用方的 test_docker::Names 登记并回收。
pub(in crate::gateway) struct Tusd {
    name: String,
    pub(in crate::gateway) port: u16,
}

impl Tusd {
    /// 镜像和参数取自部署文件，端口交给 tusd 自己挑（`-port=0`，内核在 bind 时原子分配）。
    fn start(uploads: &Path, gateway: u16, name: String) -> Self {
        let service = deployed_tusd(crate::install::COMPOSE);
        let meta = std::fs::metadata(uploads).unwrap();
        let mut docker = Command::new("docker");
        docker
            .args(["run", "-d", "--rm", "--network", "host"])
            .args(["--name", &name])
            .args(["--add-host", &format!("{FILE_HOOKS_HOST}:127.0.0.1")])
            .args(["--user", &format!("{}:{}", meta.uid(), meta.gid())])
            .args(service.read_only.then_some("--read-only"))
            .args(
                service
                    .cap_drop
                    .iter()
                    .flat_map(|cap| ["--cap-drop".to_owned(), cap.clone()]),
            )
            .args(
                service
                    .security_opt
                    .iter()
                    .flat_map(|opt| ["--security-opt".to_owned(), opt.clone()]),
            )
            .args(["-v", &format!("{}:/srv/uploads", uploads.display())])
            .args(
                service
                    .environment
                    .iter()
                    .flat_map(|(name, value)| ["--env".to_owned(), format!("{name}={value}")]),
            )
            .arg(wonton_test_images::image(&service.image))
            .args(["-host=127.0.0.1", "-port=0"]);
        for flag in service.command {
            docker.arg(if flag.starts_with("-hooks-http=") {
                format!("-hooks-http=http://{FILE_HOOKS_HOST}:{gateway}/")
            } else {
                flag
            });
        }
        let output = docker.output().expect("运行 docker");
        assert!(
            output.status.success(),
            "起不了 tusd：{}",
            String::from_utf8_lossy(&output.stderr)
        );
        Self { name, port: 0 }
    }

    /// 等 tusd 报出它挑上的端口并且确实在服务，`self.port` 填上那个端口；监听没建成（端口被占）返回 false。
    ///
    /// tusd 先建监听、再打 “You can now upload files to: http://127.0.0.1:端口/…”（`listener.Addr()`），
    /// 所以这行出来时端口已经绑好了。拿到端口再发一个 OPTIONS 核对回话的确实是 tusd（`Tus-Version`），
    /// 不是“端口连得上”就算数。
    async fn wait_ready(&mut self) -> bool {
        for _ in 0..300 {
            let Some(logs) = self.logs() else {
                return false;
            };
            if let Some(port) = listening_port(&logs) {
                if self.is_tusd(port).await {
                    self.port = port;
                    return true;
                }
            } else if logs.contains("Unable to create listener") {
                return false;
            } else if GONE.iter().any(|gone| logs.contains(gone)) {
                // 容器已经没了，日志不会再变。
                return false;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!(
            "等了 30 秒 tusd 还没开始监听：{}",
            self.logs().unwrap_or_default()
        );
    }

    /// 回这个端口的确实是 tusd：OPTIONS 会带 `Tus-Version`，别的进程不会。
    async fn is_tusd(&self, port: u16) -> bool {
        let request = hyper::Request::builder()
            .method(Method::OPTIONS)
            .uri(format!("http://127.0.0.1:{port}/_wonton/files/uploads/"))
            .header("tus-resumable", "1.0.0")
            .body(Body::empty())
            .unwrap();
        HttpClient::new()
            .send(request)
            .await
            .is_ok_and(|response| response.headers().get("tus-version").is_some())
    }

    /// 容器日志。容器已经被 `--rm` 收掉时取不到（`None`）：起不来、退出以后就是这样。
    pub(in crate::gateway) fn logs(&self) -> Option<String> {
        let output = Command::new("docker").args(["logs", &self.name]).output();
        let output = output.ok()?;
        output.status.success().then(|| {
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        })
    }
}

/// 起 tusd 并等它开始监听。
///
/// 端口由 tusd 自己挑（`-port=0`）：`free_port` 那种先绑住、拿到号码就放掉的做法，到 tusd 真去绑之间隔着建 home
/// 和 `docker run` 的几百毫秒，宿主上别的进程（出站连接也从这段临时端口里取）能把它抢走，tusd 打不开监听就退出。
pub(in crate::gateway) async fn start_tusd(
    uploads: &Path,
    gateway: u16,
    names: &mut Names,
) -> Tusd {
    let name = names.oneshot_container("tusd");
    let mut tusd = Tusd::start(uploads, gateway, name);
    assert!(
        tusd.wait_ready().await,
        "tusd 没打开监听：{}",
        tusd.logs().unwrap_or_default()
    );
    tusd
}

/// tusd 就绪那行里报的端口。
///
/// ```text
/// 2026/11/07 00:35:59.167452 You can now upload files to: http://127.0.0.1:46631/_wonton/files/uploads/
/// ```
fn listening_port(logs: &str) -> Option<u16> {
    logs.lines().rev().find_map(|line| {
        let (_, port) = line.split_once("You can now upload files to: http://127.0.0.1:")?;
        port.split('/').next()?.parse().ok()
    })
}
