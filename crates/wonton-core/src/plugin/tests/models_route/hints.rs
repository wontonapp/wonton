//! 模型出问题时的轻提示：缺默认模型、服务商报错、列表不可达；插件状态都不变。

use super::*;

impl Bed {
    pub(in super::super) async fn hints(&self) -> Vec<wonton_protocol::PluginHint> {
        self.manager
            .judged_detail(
                &PluginId::parse("app.test").unwrap(),
                &super::super::github::zh(),
            )
            .await
            .unwrap()
            .hints
    }

    fn consumer_status(&self) -> PluginStatus {
        self.manager
            .list()
            .into_iter()
            .find(|p| p.id.as_str() == "app.test")
            .unwrap()
            .status
    }

    pub(in super::super) fn assert_running(&self) {
        assert!(
            matches!(self.consumer_status(), PluginStatus::Running),
            "模型问题不改变插件状态"
        );
    }
}

#[tokio::test]
async fn missing_default_model_hints_and_the_plugin_stays_running() {
    let state = Arc::new(Mutex::new(RouteReply::default()));
    let bed = bed_with_route(state.clone()).await;
    bed.install_consumer().await;
    // 缺模型时不发补全；详情页给“没有默认模型”的轻提示，状态照常。
    assert_eq!(state.lock().unwrap().completions, 0);
    let hints = bed.hints().await;
    assert_eq!(hints.len(), 1);
    assert_eq!(
        hints[0].category,
        wonton_protocol::PluginHintCategory::ModelsNoDefaultModel
    );
    assert_eq!(hints[0].detail, None);
    bed.assert_running();

    // 默认模型出现：下一轮巡检只读列表就把提示清掉，不为路由出现补发补全。
    state.lock().unwrap().listed = true;
    let now = Instant::now();
    bed.manager
        .watch_models_at(
            vec![Bed::consumer_id()],
            false,
            now + Duration::from_secs(30),
        )
        .await;
    assert_eq!(state.lock().unwrap().completions, 0);
    assert!(bed.hints().await.is_empty());
    bed.assert_running();
}

#[tokio::test]
async fn provider_error_hints_with_detail_and_retries_every_five_minutes() {
    let state = Arc::new(Mutex::new(RouteReply {
        listed: true,
        status: StatusCode::UNAUTHORIZED,
        ..RouteReply::default()
    }));
    let bed = bed_with_route(state.clone()).await;
    bed.install_consumer().await;
    // 刚安装的一次补全被拒：轻提示带出原因，状态照常。
    assert_eq!(state.lock().unwrap().completions, 1);
    let hints = bed.hints().await;
    assert_eq!(hints.len(), 1);
    assert_eq!(
        hints[0].category,
        wonton_protocol::PluginHintCategory::ModelsProviderError
    );
    assert!(hints[0].detail.as_deref().unwrap().contains("401"));
    bed.assert_running();

    let start = Instant::now();
    let id = Bed::consumer_id();
    for seconds in [30, 60, 299] {
        bed.manager
            .watch_models_at(
                vec![id.clone()],
                false,
                start + Duration::from_secs(seconds),
            )
            .await;
    }
    assert_eq!(state.lock().unwrap().completions, 1, "复查没到点不补发");
    assert_eq!(bed.hints().await.len(), 1);
    bed.manager
        .watch_models_at(vec![id.clone()], false, start + Duration::from_secs(300))
        .await;
    assert_eq!(state.lock().unwrap().completions, 2);

    // 服务商恢复：五分钟到点复查成功，提示清掉，之后不再发。
    state.lock().unwrap().status = StatusCode::OK;
    bed.manager
        .watch_models_at(vec![id.clone()], false, start + Duration::from_secs(599))
        .await;
    assert_eq!(state.lock().unwrap().completions, 2);
    assert_eq!(bed.hints().await.len(), 1);
    bed.manager
        .watch_models_at(vec![id.clone()], false, start + Duration::from_secs(600))
        .await;
    assert_eq!(state.lock().unwrap().completions, 3);
    assert!(bed.hints().await.is_empty());
    bed.assert_running();
    for seconds in [630, 900, 1200] {
        bed.manager
            .watch_models_at(
                vec![id.clone()],
                false,
                start + Duration::from_secs(seconds),
            )
            .await;
    }
    assert_eq!(state.lock().unwrap().completions, 3);
}

#[tokio::test]
async fn unreachable_model_list_reads_as_not_connected() {
    let state = Arc::new(Mutex::new(RouteReply {
        listed: true,
        catalog_status: StatusCode::INTERNAL_SERVER_ERROR,
        ..RouteReply::default()
    }));
    let bed = bed_with_route(state.clone()).await;
    bed.install_consumer().await;
    // 列表都拿不到：事实上没接上，归 models_not_connected（ADR-0055 没写这一类，PR 里说明）。
    let hints = bed.hints().await;
    assert_eq!(hints.len(), 1);
    assert_eq!(
        hints[0].category,
        wonton_protocol::PluginHintCategory::ModelsNotConnected
    );
    assert!(hints[0].detail.is_some());
    bed.assert_running();

    // 列表回来：签发对上账、探测通过，提示清掉。
    state.lock().unwrap().catalog_status = StatusCode::OK;
    assert!(bed.manager.models_route().is_some());
    assert_eq!(bed.manager.store.model_keys().all().unwrap().len(), 1);
    let failures = bed.manager.reconcile_models().await;
    assert!(failures.is_empty(), "{failures:?}");
    bed.manager
        .watch_models_at(vec![Bed::consumer_id()], true, Instant::now())
        .await;
    assert!(bed.hints().await.is_empty());
    bed.assert_running();

    // 网关停了：详情页现场推导成“没接上”，没有原始原因可带。
    bed.manager.set(
        &PluginId::parse("system.models").unwrap(),
        PluginStatus::Stopped,
        None,
    );
    bed.manager
        .watch_models_at(vec![Bed::consumer_id()], false, Instant::now())
        .await;
    let hints = bed.hints().await;
    assert_eq!(hints.len(), 1);
    assert_eq!(
        hints[0].category,
        wonton_protocol::PluginHintCategory::ModelsNotConnected
    );
    assert_eq!(hints[0].detail, None);
    bed.assert_running();
}
