//! 通话中的群聊带 widget 入口，入口的页面开得出来、关得回去。

use super::super::super::ClientCore;
use super::super::chat::{CALL_ROOM_ID, ROOM_ID};
use wonton_protocol::{Action, PageAction, TabState};

/// 通话中的群聊：时间线带 widget 入口和“通话中”，入口的页面开得出来、关得回去；别的房间没有入口。
#[test]
fn the_call_room_offers_a_widget_page() {
    let dir = std::env::temp_dir().join(format!("wonton-ui-fake-call-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let core = ClientCore::new_ui_fake(dir.to_string_lossy().into_owned()).unwrap();
    // 核心自己带运行时，不能在异步上下文里释放：只有取时间线这两步放进一个临时的运行时。
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let first = |room_id: &str| {
        let target = wonton_protocol::TimelineTarget {
            room_id: room_id.into(),
            thread_root: None,
        };
        runtime.block_on(async {
            let timeline = core.subscribe_timeline(target).await.unwrap();
            timeline.next().await.unwrap()
        })
    };
    let quiet = first(ROOM_ID);
    assert!(quiet.widgets.is_empty() && !quiet.call_active);
    let call = first(CALL_ROOM_ID);
    assert!(call.call_active);
    let [entry] = call.widgets.as_slice() else {
        panic!("the call room must have exactly one widget entry");
    };

    core.dispatch(Action::Pages {
        action: PageAction::OpenPage {
            tab: entry.tab.clone(),
        },
    })
    .unwrap();
    let pages = core.pages();
    assert_eq!(pages.stack.len(), 1);
    assert_eq!(pages.stack[0].tab, entry.tab);
    assert_eq!(pages.stack[0].page.state, TabState::Ready);
    core.dispatch(Action::Pages {
        action: PageAction::ClosePage,
    })
    .unwrap();
    assert!(core.pages().stack.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
