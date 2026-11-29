use super::super::super::files::regex_escape;

/// Tuwunel：本地按标签拉；CI 经 `WONTON_TEST_IMAGES` 指到镜像仓库副本（wonton-test-images）。
pub(crate) fn image() -> String {
    wonton_test_images::image("ghcr.io/matrix-construct/tuwunel:v2.0.0")
}

/// 一台测试服务器的最小联邦配置：TLS 自签证书和 dual_protocol 与正式安装一致（ADR-0050）。
/// 出站一律拨 TLS（实测：明文对端握手直接失败），没有 [global.tls] 就联邦不通。
pub(crate) fn cluster_config(
    server_name: &str,
    peers: &[&str],
    registration_secret: &str,
) -> String {
    let list = peers
        .iter()
        .map(|peer| format!("'^{}$'", regex_escape(peer)))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "[global]\nserver_name = \"{server_name}\"\n\
             database_path = \"/var/lib/tuwunel\"\naddress = \"0.0.0.0\"\nport = 8448\n\
             allow_federation = true\ntrusted_servers = []\nip_range_denylist = []\n\
             allow_registration = false\n\
             registration_shared_secret = \"{registration_secret}\"\n\
             create_admin_room = true\n\
             allow_invalid_tls_certificates = true\n\
             allowed_remote_server_names_experimental = [{list}]\n\
             \n[global.jwt]\nenable = true\nformat = \"EDDSA\"\nalgorithm = \"EdDSA\"\n\
             require_exp = true\nregister_user = true\nissuer = [\"wonton-core\"]\n\
             audience = [\"tuwunel\"]\n\
             \n[global.tls]\n\
             certs = \"/etc/tuwunel/tls/tls.crt\"\n\
             key = \"/etc/tuwunel/tls/tls.key\"\n\
             # 测试的客户端 API 走明文（http://127.0.0.1:<映射端口>），和正式安装的 8008 一样。\n\
             dual_protocol = true\n"
    )
}

/// 从生成的配置里读服务器名（容器的网络别名要用它）。
pub(crate) fn config_server_name(dir: &tempfile::TempDir, file: &str) -> String {
    std::fs::read_to_string(dir.path().join(file))
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("server_name = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("配置里有 server_name")
        .to_owned()
}

/// `docker run` 在镜像名之前的参数：网络别名、配置和证书挂载、代理置空。
pub(crate) fn docker_run_args(
    dir: &tempfile::TempDir,
    network: &str,
    index: usize,
    name: &str,
    server_name: &str,
    config_file: &str,
) -> Vec<String> {
    vec![
        "run".to_owned(),
        "--detach".to_owned(),
        "--name".to_owned(),
        name.to_owned(),
        "--publish".to_owned(),
        "127.0.0.1::8448".to_owned(),
        "--network".to_owned(),
        network.to_owned(),
        "--network-alias".to_owned(),
        server_name.to_owned(),
        "--volume".to_owned(),
        format!(
            "{}:/etc/tuwunel/tuwunel.toml:ro",
            dir.path().join(config_file).display()
        ),
        "--volume".to_owned(),
        format!(
            "{}:/etc/tuwunel/tls/tls.crt:ro",
            dir.path().join(format!("{index}.crt")).display()
        ),
        "--volume".to_owned(),
        format!(
            "{}:/etc/tuwunel/tls/tls.key:ro",
            dir.path().join(format!("{index}.key")).display()
        ),
        "--env".to_owned(),
        "TUWUNEL_CONFIG=/etc/tuwunel/tuwunel.toml".to_owned(),
        // 本机 Docker 客户端配了代理时会自动注入容器（大小写各一套），联邦出站会全走宿主
        // 代理然后失败（实测坑），全部置空。
        "--env".to_owned(),
        "HTTP_PROXY=".to_owned(),
        "--env".to_owned(),
        "HTTPS_PROXY=".to_owned(),
        "--env".to_owned(),
        "http_proxy=".to_owned(),
        "--env".to_owned(),
        "https_proxy=".to_owned(),
        "--env".to_owned(),
        "NO_PROXY=".to_owned(),
        "--env".to_owned(),
        "no_proxy=".to_owned(),
    ]
}
