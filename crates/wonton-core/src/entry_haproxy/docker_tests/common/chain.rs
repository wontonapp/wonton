//! 整条链：起入口、连接器和客户端容器，从客户端容器发请求。

use std::process::Command;

use crate::entry_compose::HAPROXY_IMAGE;
use crate::entry_haproxy::model::Trust;
use crate::test_docker::{Names, ensure_image};

use super::{
    BACKEND_CONFIG, CURL, Chain, From, connected_engine, connector_config, setup_network,
    spawn_chain, wait_loaded, write_files,
};

impl Chain {
    pub(crate) async fn start(trust: Trust, lan_forward: Option<&str>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let certs = dir.path().join("certs");
        let engine = connected_engine();
        let image = ensure_image(&engine, &wonton_test_images::image(HAPROXY_IMAGE)).await;
        let image_curl = ensure_image(&engine, &wonton_test_images::image(CURL)).await;
        let mut names = Names::new();
        let setup = setup_network(&mut names);
        let proxy = matches!(trust, Trust::ProxyV2);
        let config = write_files(dir.path(), trust, &setup, lan_forward.is_some());
        let gateway_cfg = dir.path().join("gateway.cfg");
        std::fs::write(&gateway_cfg, BACKEND_CONFIG).unwrap();
        let connector_cfg = dir.path().join("connector.cfg");
        std::fs::write(&connector_cfg, connector_config(proxy)).unwrap();
        let started = spawn_chain(
            &mut names,
            &setup,
            &image,
            &image_curl,
            &certs,
            &config,
            &gateway_cfg,
            &connector_cfg,
        );
        wait_loaded(&started.gateway);
        wait_loaded(&started.entry);
        wait_loaded(&started.connector);
        wait_loaded(&started.connector_b);
        Self {
            _names: names,
            _dir: dir,
            entry4: setup.entry4,
            connector4: setup.connector4,
            connector4b: setup.connector4b,
            connector6: setup.connector6,
            connector6b: setup.connector6b,
            client_a: started.client_a,
            client_b: started.client_b,
            client4a: setup.client4a,
        }
    }

    /// 从客户端容器发一个请求；返回 (状态码, 响应头, 响应体, curl 的 stderr)。
    /// 头和体落在容器里的固定路径，再用 `docker exec cat` 取出来。
    pub(crate) fn request(
        &self,
        url_host: &str,
        from: From,
        address: &str,
        extra: &[&str],
    ) -> (u16, String, String, String) {
        let port = 8443;
        let url = format!("https://{url_host}:{port}/");
        let container = match from {
            From::A => &self.client_a,
            From::B => &self.client_b,
        };
        let output = Command::new("docker")
            .args(["exec", container, "curl"])
            .args([
                "-sS",
                "--noproxy",
                "*",
                "--resolve",
                &format!("{url_host}:{port}:{address}"),
                "--cacert",
                "/certs/site.pem",
                "-D",
                "/tmp/headers",
                "-o",
                "/tmp/body",
                "-w",
                "%{http_code}",
            ])
            .args(extra)
            .arg(&url)
            .output()
            .unwrap();
        let status = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .unwrap_or(0);
        let headers = super::docker(&["exec", container, "cat", "/tmp/headers"]).1;
        let text = super::docker(&["exec", container, "cat", "/tmp/body"]).1;
        (
            status,
            headers,
            text,
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }
}
