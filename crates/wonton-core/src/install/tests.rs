use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use jsonwebtoken::{Algorithm, DecodingKey, Validation};

use super::*;
use crate::matrix::issuer::Issuer;

#[test]
fn init_creates_secrets_once_and_keeps_them_on_rerun() {
    let dir = tempfile::tempdir().unwrap();
    let first = init(dir.path(), Some("home.wonton.internal")).unwrap();
    assert!(
        first
            .created
            .contains(&dir.path().join("secrets/matrix-jwt.pem"))
    );
    let key = fs::read_to_string(dir.path().join("secrets/matrix-jwt.pem")).unwrap();
    let config = fs::read_to_string(dir.path().join("secrets/tuwunel/tuwunel.toml")).unwrap();
    let mode = |path: &str| {
        fs::metadata(dir.path().join(path))
            .unwrap()
            .permissions()
            .mode()
            & 0o777
    };
    assert_eq!(mode("secrets"), 0o700);
    assert_eq!(mode("secrets/matrix-jwt.pem"), 0o600);
    assert_eq!(mode("secrets/tuwunel"), 0o700);
    assert_eq!(mode("secrets/tuwunel/tuwunel.toml"), 0o600);
    assert_eq!(mode("secrets/peer-tls"), 0o700);
    assert_eq!(mode("secrets/peer-tls/peer.pem"), 0o600, "对外的证书");
    assert_eq!(mode("secrets/peer-tls/peer.key"), 0o600, "对外证书的私钥");
    assert_eq!(mode("secrets/peer-tls/trust.pem"), 0o644, "信任包");
    assert_eq!(mode("secrets/tuwunel/wonton-fed.toml"), 0o600);
    assert_eq!(mode("wonton"), 0o755, "主机上的 wonton 命令要能执行");

    let again = init(dir.path(), None).unwrap();
    assert!(again.created.is_empty(), "{again:?}");
    assert_eq!(
        fs::read_to_string(dir.path().join("secrets/matrix-jwt.pem")).unwrap(),
        key
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("secrets/tuwunel/tuwunel.toml")).unwrap(),
        config
    );
    assert!(
        init(dir.path(), Some("home.wonton.internal")).is_ok(),
        "重装不换证书和名单文件"
    );
    assert!(
        init(dir.path(), Some("other.example")).is_err(),
        "server_name 不能改"
    );
}

fn recorded(dir: &Path) -> String {
    fs::read_to_string(dir.join("secrets/matrix-server-name"))
        .unwrap()
        .trim()
        .to_owned()
}
#[test]

fn without_a_requested_name_each_install_gets_its_own_random_one() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    init(a.path(), None).unwrap();
    init(b.path(), None).unwrap();
    let name = recorded(a.path());
    assert_ne!(name, recorded(b.path()));
    let label = name.strip_suffix(".wonton.internal").unwrap();
    assert_eq!(label.len(), 24, "{name}");
    assert!(
        label
            .bytes()
            .all(|c| matches!(c, b'a'..=b'z' | b'2'..=b'7'))
    );

    init(a.path(), None).unwrap();
    assert_eq!(recorded(a.path()), name, "再执行一次不换名字");
}

/// 记录之前装的服务器：Tuwunel 的数据库里全是原来的名字，接着用它。
/// 更早的安装把 `tuwunel.toml` 放在 `secrets/` 根上、自签证书当 Tuwunel 的 TLS 证书，升级时分别归位。
#[test]
fn an_install_from_before_the_record_keeps_its_name_and_moves_its_files() {
    let dir = tempfile::tempdir().unwrap();
    // 私用名才有旧的自签证书，配置和证书都得跟着搬。
    init(dir.path(), Some("home.wonton.internal")).unwrap();
    let secrets = dir.path().join("secrets");
    fs::remove_file(secrets.join("matrix-server-name")).unwrap();
    for name in ["peer.pem", "peer.key"] {
        fs::remove_file(secrets.join("peer-tls").join(name)).unwrap();
    }
    fs::write(secrets.join("tuwunel/tuwunel-tls.crt"), "OLD CERT").unwrap();
    fs::write(secrets.join("tuwunel/tuwunel-tls.key"), "OLD KEY").unwrap();
    fs::rename(
        secrets.join("tuwunel/tuwunel.toml"),
        secrets.join("tuwunel.toml"),
    )
    .unwrap();
    for name in ["tuwunel-tls.crt", "tuwunel-tls.key"] {
        fs::rename(secrets.join("tuwunel").join(name), secrets.join(name)).unwrap();
    }
    let report = init(dir.path(), None).unwrap();
    assert_eq!(recorded(dir.path()), "home.wonton.internal");
    assert!(
        report
            .created
            .contains(&dir.path().join("secrets/matrix-server-name"))
    );
    assert!(!secrets.join("tuwunel.toml").exists(), "旧位置的配置挪走");
    assert!(
        secrets.join("tuwunel/tuwunel.toml").exists(),
        "配置挪进子目录"
    );
    for name in ["tuwunel-tls.crt", "tuwunel-tls.key"] {
        assert!(!secrets.join(name).exists(), "旧位置的 {name} 还在");
    }
    for name in ["peer.pem", "peer.key"] {
        assert!(
            secrets.join("peer-tls").join(name).exists(),
            "{name} 挪进材料目录"
        );
    }
    assert!(init(dir.path(), Some("home.example")).is_err());
}

/// 核心用私钥签的登录令牌，Tuwunel 拿配置里的公钥验得过：两边是同一对密钥。
#[test]
fn the_public_key_in_the_tuwunel_config_verifies_the_core_tokens() {
    let dir = tempfile::tempdir().unwrap();
    init(dir.path(), None).unwrap();
    let private = fs::read_to_string(dir.path().join("secrets/matrix-jwt.pem")).unwrap();
    let config = fs::read_to_string(dir.path().join("secrets/tuwunel/tuwunel.toml")).unwrap();
    let public = config
        .split("key = \"\"\"\n")
        .nth(1)
        .and_then(|rest| rest.split("\"\"\"").next())
        .unwrap();
    let token = Issuer::from_pem(&private).unwrap().login_token("owner");
    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_audience(&["tuwunel"]);
    let key = DecodingKey::from_ed_pem(public.as_bytes()).unwrap();
    assert!(jsonwebtoken::decode::<serde_json::Value>(&token, &key, &validation).is_ok());
}

#[test]
fn bad_server_names_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["", "Home.example", "a..b", "home_example"] {
        assert!(init(dir.path(), Some(name)).is_err(), "{name}");
    }
}
