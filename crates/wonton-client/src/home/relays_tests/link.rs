//! 经 HomeLink 的编辑流程：加载中编辑成败对在途读的影响，未知阶段可改，没取到过表不许存。

use super::super::*;
use super::common::idle_home;

#[tokio::test]
async fn a_failed_edit_while_loading_keeps_the_in_flight_load() {
    let (_dir, home) = idle_home().await;
    home.view
        .send_modify(|view| view.relays.phase = Some(RelaySettingsPhase::Loading));
    let before = home.lock_relays().epoch;
    let error = home
        .edit_relays(|_| {
            Err(CoreError::NotReady {
                reason: "boom".into(),
            })
        })
        .unwrap_err();
    assert!(matches!(error, CoreError::NotReady { .. }));
    // 在途的 GET 回来时 epoch 必须还对得上，否则这份设置永远停在 Loading。
    assert_eq!(home.lock_relays().epoch, before);
    assert_eq!(home.view().relays.phase, Some(RelaySettingsPhase::Loading));
}

#[tokio::test]
async fn a_successful_edit_while_loading_discards_the_in_flight_load() {
    let (_dir, home) = idle_home().await;
    home.view
        .send_modify(|view| view.relays.phase = Some(RelaySettingsPhase::Loading));
    let before = home.lock_relays().epoch;
    home.edit_relays(|_| Ok(())).unwrap();
    assert_eq!(home.view().relays.phase, Some(RelaySettingsPhase::Ready));
    // 成功的编辑作废在途的读，免得旧快照回来盖掉刚改的这份。
    assert_ne!(home.lock_relays().epoch, before);
}

#[tokio::test]
async fn an_unknown_phase_can_still_be_edited_and_becomes_ready() {
    let (_dir, home) = idle_home().await;
    home.view
        .send_modify(|view| view.relays.phase = Some(RelaySettingsPhase::Other));
    home.edit_relays(|view| {
        view.entries = Vec::new();
        Ok(())
    })
    .unwrap();
    assert_eq!(home.view().relays.phase, Some(RelaySettingsPhase::Ready));
    assert!(home.view().relays.dirty);
}

#[tokio::test]
async fn saving_before_any_table_loaded_is_refused() {
    let (_dir, home) = idle_home().await;
    home.view.send_modify(|view| {
        view.relays.phase = Some(RelaySettingsPhase::Ready);
        view.proxy = Some(ProxySettings {
            host: "127.0.0.1".into(),
            port: 1,
            username: "u".into(),
            password: "p".into(),
            domain: "wonton.localhost".into(),
        });
    });
    *home.core_url.lock().unwrap() = Some("http://127.0.0.1:1/".parse().unwrap());
    // 一次都没取到过表，entries 是空的；交上去等于把服务端的项全删了。
    let error = home.save_relays().unwrap_err();
    assert!(matches!(error, CoreError::NotReady { .. }), "{error:?}");
    assert_eq!(home.view().relays.phase, Some(RelaySettingsPhase::Ready));
}
