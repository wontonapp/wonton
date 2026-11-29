//! 主人填写的密钥：必填的没填先等、不认识的键拒绝、值进容器但不进详情、重装沿用、升级只问新增和没填的。

use wonton_protocol::PluginState;

use super::super::github::zh;

use super::common::*;

#[tokio::test]
async fn installing_without_a_required_input_waits_until_it_is_filled() {
    let (_github, docker, m, _dir) = manager().await;
    let (preview, _stage) = preview_of(&m, &hello_with_input("1.0.0", true)).await;
    assert_eq!(preview.secret_inputs.len(), 1);
    assert!(preview.secret_inputs[0].required);
    m.install_source(&install_request(&preview)).await.unwrap();
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert_eq!(installed.status, PluginState::NeedsConfiguration);
    let detail = m.judged_detail(&id(), &zh()).await.unwrap();
    let input = detail
        .secret_inputs
        .iter()
        .find(|input| input.name == "token")
        .unwrap();
    assert!(input.required);
    assert!(!input.filled);

    m.set_secret_input(&id(), "token", Some("s3cret"), &zh())
        .await
        .unwrap();
    let installed = m.installed_plugin(&id(), &zh()).unwrap();
    assert!(matches!(installed.status, PluginState::Running { .. }));
    let web = super::super::super::names::container_name("app-hello", "web");
    assert!(docker.env(&web).iter().any(|value| value == "TOKEN=s3cret"));
}

#[tokio::test]
async fn an_unknown_key_is_rejected() {
    let (_github, _docker, m, _dir) = manager().await;
    let (preview, _stage) = preview_of(&m, &hello_with_input("1.0.0", true)).await;
    let mut request = install_request(&preview);
    request.secrets = [
        ("token".to_owned(), secret("x")),
        ("nope".to_owned(), secret("y")),
    ]
    .into();
    let err = m.install_source(&request).await.unwrap_err();
    assert_eq!(err.kind(), "invalid_input", "{err}");
    assert!(err.to_string().contains("nope"), "{err}");
}

#[tokio::test]
async fn the_value_reaches_the_container_but_not_the_detail() {
    let (_github, docker, m, _dir) = manager().await;
    let (preview, _stage) = preview_of(&m, &hello_with_input("1.0.0", true)).await;
    let mut request = install_request(&preview);
    request.secrets = [("token".to_owned(), secret("s3cret"))].into();
    m.install_source(&request).await.unwrap();
    let detail = m.judged_detail(&id(), &zh()).await.unwrap();
    let line = detail
        .secret_inputs
        .iter()
        .find(|l| l.name == "token")
        .unwrap();
    assert!(line.filled);
    assert!(line.changed_at_ms.is_some());
    assert!(!serde_json::to_string(&detail).unwrap().contains("s3cret"));
    let web = super::super::super::names::container_name("app-hello", "web");
    assert!(
        docker.env(&web).iter().any(|e| e == "TOKEN=s3cret"),
        "{:?}",
        docker.env(&web)
    );
}

#[tokio::test]
async fn a_reinstall_reuses_the_filled_value() {
    let (_github, _docker, m, _dir) = manager().await;
    let compose = hello_with_input("1.0.0", true);
    let (preview, _stage) = preview_of(&m, &compose).await;
    let mut request = install_request(&preview);
    request.secrets = [("token".to_owned(), secret("kept"))].into();
    m.install_source(&request).await.unwrap();
    m.uninstall(&id(), false, &zh()).await.unwrap();
    let (again, _stage) = preview_of(&m, &compose).await;
    m.install_source(&install_request(&again)).await.unwrap();
    let detail = m.judged_detail(&id(), &zh()).await.unwrap();
    assert!(detail.secret_inputs[0].filled, "填过的沿用");
}

#[tokio::test]
async fn an_upgrade_only_asks_for_new_and_unfilled_inputs() {
    let (github, _docker, m, _dir) = manager().await;
    let v1 = hello_with_input("1.0.0", true).replace(
        "  secrets:",
        "  secrets:\n    other:\n      input:\n        title: {en: Other}\n        required: false\n",
    );
    github.publish(REPO, "v1.0.0", &[("docker-compose.yml", &v1)]);
    let (preview, _stage) = preview_of(&m, &v1).await;
    let mut first = install_request(&preview);
    first.secrets = [("token".to_owned(), secret("kept"))].into();
    m.install_source(&first).await.unwrap();
    let v2 = v1.replace("app.hello\n  version: 1.0.0", "app.hello\n  version: 1.1.0");
    let _ = github;
    let asked = m
        .preview_upgrade(
            &id(),
            super::super::super::UpgradeTo::Upload(Box::new(package(&v2))),
            None,
            &zh(),
        )
        .await
        .unwrap();
    let names: Vec<_> = asked
        .secret_inputs
        .iter()
        .map(|l| l.name.as_str())
        .collect();
    assert!(
        !names.contains(&"token"),
        "还没填的 token 已经填过：{names:?}"
    );
    assert!(names.len() <= 1, "{names:?}");
}
