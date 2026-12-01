//! 网关丢状态或凭据过期：对账按记下的同一个值补签发，使用方不用重启。

use super::*;

#[tokio::test]
pub(crate) async fn the_gateway_gets_lost_or_stale_credentials_back_from_the_core() {
    let bed = bed().await;
    bed.manager
        .install(&consumer(), &models(), super::langs())
        .await
        .unwrap();
    let key = web_env(&bed)["KEY"].clone();
    // 网关的数据丢了：对账时用同一个值重新签发，使用方不用重启。
    bed.keys.lock().unwrap().clear();
    assert!(bed.manager.reconcile_models().await.is_empty());
    assert_eq!(bed.keys.lock().unwrap()["app.test"], key);
    // 网关里的同名凭据不是这个值（issue 不改动已有的）：验证得到 401，先吊销再签发。
    bed.keys
        .lock()
        .unwrap()
        .insert("app.test".into(), "stale".into());
    assert!(bed.manager.reconcile_models().await.is_empty());
    assert_eq!(bed.keys.lock().unwrap()["app.test"], key);
}
