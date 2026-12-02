//! 假数据塞满订阅、操作不落到作用域。

use std::sync::atomic::Ordering;

use super::super::super::ClientCore;
use super::super::chat::ROOM_ID;
use wonton_protocol::{
    Action, AppsAction, BarEntry, BotChatAvailability, HomeStatus, OnboardingStep, PageAction,
};

/// 假数据塞进了各订阅、操作不落到作用域：漏填字段或写坏类型在这里就炸。
#[test]
fn seeded_views_are_set_and_dispatch_is_inert() {
    let dir = std::env::temp_dir().join(format!("wonton-ui-fake-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let core = ClientCore::new_ui_fake(dir.to_string_lossy().into_owned()).unwrap();
    assert!(core.ui_fake.load(Ordering::SeqCst));
    assert_eq!(core.home().status, HomeStatus::Connected);
    assert_eq!(core.servers().servers.len(), 1);
    assert_eq!(core.chat().rooms[0].room_id, ROOM_ID);
    assert!(core.chat().rooms[1].call_active);
    // 私聊对象可用：夜跑在 Echo 私聊里点发送，不能因为资格未知被禁用。
    assert!(
        core.chat()
            .bots
            .iter()
            .all(|bot| bot.availability == BotChatAvailability::Available)
    );
    assert_eq!(core.pages().tab, BarEntry::Agent);
    assert_eq!(core.onboarding().step, Some(OnboardingStep::Finished));
    assert_eq!(core.plugins().installed.unwrap().plugins[0].title, "Notes");
    // 作用域的首帧是后台算完才发的：等一会儿，确认它盖不掉假数据。
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(core.home().status, HomeStatus::Connected);
    assert_eq!(core.chat().rooms[0].name, "Echo");
    assert_eq!(
        core.plugins().actions,
        [AppsAction::Store, AppsAction::AddSource]
    );
    assert_eq!(core.pages().tab, BarEntry::Agent);
    assert_eq!(core.onboarding().step, Some(OnboardingStep::Finished));
    // 操作不落到作用域。
    assert!(
        core.dispatch(Action::Pages {
            action: PageAction::SelectBarItem {
                entry: BarEntry::Apps,
            },
        })
        .is_ok()
    );
    assert!(
        core.dispatch(Action::Plugins {
            action: wonton_protocol::PluginAction::RefreshPlugins
        })
        .is_ok()
    );
    assert_eq!(core.pages().tab, BarEntry::Apps);
    let _ = std::fs::remove_dir_all(&dir);
}
