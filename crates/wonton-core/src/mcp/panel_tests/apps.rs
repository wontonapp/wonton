//! MCP Apps 的转发：调用不带用户和能力、只能调声明给界面的工具、资源保留 meta。

use super::*;

#[tokio::test]
async fn app_calls_carry_no_person_or_capabilities() {
    let (s, b, _fake) = bot("com.example.agent").await;
    s.call_as(
        &b.caller,
        "wonton__pin_page",
        json!({"plugin": "app.example.notes", "resource_uri": "ui://monitor", "target": "room"}),
    )
    .await;
    let plugin = b.plugin();
    let bus = s.bus.clone();
    let call = tokio::spawn(async move {
        bus.app_call(
            &plugin,
            "delete",
            json!({"name": "x"}).as_object().cloned().unwrap(),
        )
        .await
    });
    let card = s.cards.wait_for(1).await;
    s.bus
        .confirmations()
        .answer(&card.id, Answer::Approve, None)
        .unwrap();
    assert!(call.await.unwrap().is_ok());
    let metas = s.notes.received_meta.lock().unwrap();
    let last = metas.last().unwrap().as_ref().expect("调用送达插件");
    assert!(
        !last.0.contains_key(TOOL_CALL_USER_META),
        "界面的调用不带用户：{last:?}"
    );
    assert!(
        !last.0.contains_key(TOOL_CALL_CAPABILITIES_META),
        "界面的调用不带能力：{last:?}"
    );
}

#[tokio::test]
async fn only_tools_declared_for_the_app_are_callable() {
    let (s, b, _fake) = bot("com.example.agent").await;
    s.call_as(
        &b.caller,
        "wonton__pin_page",
        json!({"plugin": "app.example.notes", "resource_uri": "ui://monitor", "target": "room"}),
    )
    .await;
    let tools = s.bus.app_tools(&b.plugin()).await.unwrap();
    let names: Vec<&str> = tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(names, ["search", "delete"]);

    let called = s
        .bus
        .app_call(
            &b.plugin(),
            "search",
            json!({"name": "x"}).as_object().cloned().unwrap(),
        )
        .await
        .unwrap();
    assert!(!called.is_error.unwrap_or(false));
    let refused = s
        .bus
        .app_call(
            &b.plugin(),
            "delete",
            json!({"name": "x"}).as_object().cloned().unwrap(),
        )
        .await
        .unwrap();
    // delete 声明给了界面，但没标只读：要确认，没人回答时结果是一条错误，不是调度错误。
    assert_eq!(refused.is_error, Some(true));
}

#[tokio::test]
async fn app_resources_keep_their_meta() {
    let (s, b, _fake) = bot("com.example.agent").await;
    s.call_as(
        &b.caller,
        "wonton__pin_page",
        json!({"plugin": "app.example.notes", "resource_uri": "ui://monitor", "target": "room"}),
    )
    .await;
    let result = s.bus.app_read(&b.plugin(), "ui://monitor").await.unwrap();
    let resource = &result.contents[0];
    assert!(matches!(
        resource,
        rmcp::model::ResourceContents::TextResourceContents { .. }
    ));
    let meta = match resource {
        rmcp::model::ResourceContents::TextResourceContents { meta, .. } => meta.as_ref().unwrap(),
        _ => unreachable!(),
    };
    assert_eq!(
        meta.0["ui"]["csp"]["connectDomains"][0],
        "https://api.example.com"
    );
}
