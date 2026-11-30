//! 打开后给局域网客户端的账号：只给主人的接口带密码，地址用宣告地址，用户名保持内部邮箱。

use super::*;

#[tokio::test]
async fn a_client_port_stays_closed_until_the_switch_then_shows_the_account() {
    let (docker, m, _detected, _dir) = on(office()).await;
    let port = web_port().await;
    let compose = with_client(port, CLIENT);
    assert_eq!(ports_of(&parsed(&compose)), [port, 445], "全部局域网端口");
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    assert_eq!(published(&docker, "smb"), Value::Null);
    let langs = Languages::default();
    let closed = m.judged_detail(&id(), &langs).await.unwrap();
    assert_eq!(closed.lan_webui.unwrap().client, None);

    let opened = m.set_lan_webui(id(), true, langs.clone()).await.unwrap();
    let offer = opened.lan_webui.unwrap();
    assert_eq!(offer.client_problem, None);
    let client = offer.client.expect("开着就有账号");
    assert_eq!(client.addresses, ["http://192.168.0.10:4533"]);
    assert_eq!(client.username, m.cfg.owner);
    let installed = m.installed_detail(&id(), &langs).unwrap();
    assert_eq!(
        installed.lan_webui.unwrap().client,
        None,
        "只有主人的接口带密码"
    );
    let secrets = m.store.secrets().load(&id()).unwrap().unwrap();
    let values = crate::plugin::secrets::generated_values(
        &parsed(&compose).manifest,
        &secrets,
        &crate::plugin::languages::Languages::default(),
    );
    assert_eq!(client.password, values.unwrap()["pw"]);

    let closed = m.set_lan_webui(id(), false, langs).await.unwrap();
    assert_eq!(closed.lan_webui.unwrap().client, None);
}

#[tokio::test]
async fn a_lan_client_uses_the_internal_email_before_and_after_profile_updates() {
    let (_docker, m, _detected, _dir) = on(office()).await;
    let compose = with_client(web_port().await, &CLIENT.replace("{user}", "{email}"));
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let opened = m
        .set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    assert_eq!(
        opened.lan_webui.unwrap().client.unwrap().username,
        "owner@wonton.internal"
    );
    m.cfg
        .profile
        .update(&wonton_protocol::OwnerProfileUpdate {
            display_name: "主人".into(),
            email: Some("changed@example.com".into()),
        })
        .unwrap();
    let detail = m.judged_detail(&id(), &Languages::default()).await.unwrap();
    assert_eq!(
        detail.lan_webui.unwrap().client.unwrap().username,
        "owner@wonton.internal"
    );
}

/// 启动器声明了宣告地址时，客户端的连接地址用宣告地址，不用容器记录里的通配地址。
#[tokio::test]
async fn the_client_address_uses_the_announced_address() {
    let (_docker, m, _detected, _dir) = on_announced(office(), "192.168.0.5").await;
    let compose = with_client(web_port().await, CLIENT);
    m.install(&compose, &granted(&compose), super::langs())
        .await
        .unwrap();
    let opened = m
        .set_lan_webui(id(), true, Languages::default())
        .await
        .unwrap();
    let client = opened.lan_webui.unwrap().client.expect("开着就有地址");
    assert_eq!(client.addresses, ["http://192.168.0.5:4533"]);
}
