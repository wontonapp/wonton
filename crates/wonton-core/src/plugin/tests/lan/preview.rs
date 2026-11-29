//! 预览列出每个端口和装不上的原因；端口被别的插件占了，什么都还没起就拒掉。

use super::*;

#[tokio::test]
async fn previews_show_each_port_and_why_it_cannot_be_installed() {
    let (_docker, m, detected, _dir) = on(office()).await;
    let package = PluginPackage::parse(&samba(""), &super::langs()).unwrap();
    let preview = m
        .preview_install(&package, &Languages::default())
        .await
        .unwrap();
    assert_eq!(preview.blocked, None);
    let lines: Vec<&str> = preview
        .notices
        .iter()
        .filter(|n| n.emphasis)
        .map(|n| n.text.as_str())
        .collect();
    let place = &super::message(
        "plugin-settings-lan-bound",
        &[("interface", "eno1"), ("ip", "192.168.0.10")],
    );
    let line = |key: &str| {
        super::message(
            "plugin-settings-lan-port-line",
            &[("service", "samba"), ("key", key), ("place", place)],
        )
    };
    let line_445 = line("445/tcp");
    let line_137 = line("137/udp");
    assert!(lines.contains(&line_445.as_str()), "{lines:?}");
    assert!(lines.contains(&line_137.as_str()), "{lines:?}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains(&super::message("plugin-settings-lan-direct-notice", &[],))),
        "{lines:?}"
    );

    // 默认路由走 Tailscale：不自动选，装不上，原因写清。
    let mut tunnel = office();
    tunnel.routes[0].interface = "tailscale0".into();
    *detected.lock().unwrap() = Ok(tunnel);
    let preview = m
        .preview_install(&package, &Languages::default())
        .await
        .unwrap();
    let blocked = preview.blocked.expect("装不上");
    assert!(blocked.contains("tailscale0"), "{blocked}");
    let compose = samba("");
    let err = m
        .install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "lan_unavailable", "{err}");
    assert!(m.list().is_empty());

    // 检测容器起不来也一样。
    *detected.lock().unwrap() = Err("没有权限".into());
    let err = m
        .install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "lan_unavailable", "{err}");
    assert!(err.to_string().contains("没有权限"), "{err}");
}

#[tokio::test]
async fn ports_taken_by_another_plugin_are_refused_before_anything_starts() {
    let (docker, m, _, _dir) = on(office()).await;
    let first = samba("");
    m.install(&first, &granted(&first), super::langs())
        .await
        .unwrap();
    let second = samba("").replace("id: app.test", "id: app.other");
    let package = PluginPackage::parse(&second, &super::langs()).unwrap();
    let preview = m
        .preview_install(&package, &Languages::default())
        .await
        .unwrap();
    let blocked = preview.blocked.expect("端口冲突");
    assert!(
        blocked.contains("445/tcp") && blocked.contains("app.test"),
        "{blocked}"
    );
    let before = docker.writes().len();
    let err = m
        .install(&second, &granted(&second), super::langs())
        .await
        .unwrap_err();
    assert_eq!(err.kind(), "conflict", "{err}");
    assert_eq!(docker.writes().len(), before, "冲突时什么也不建");
}
