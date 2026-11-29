//! 页面栈、我的应用和面板的 ViewModel 映射。

use wonton_protocol::{ChatViewModel, OpenPage, PagesViewModel, PanelScope, PluginsViewModel};

use super::PagesState;
use super::panel_view::main_panel;

mod availability;
mod bar;
mod build;
mod compose;
mod label;
mod metadata;
mod page_state;
mod rows;
mod tab;
mod url;
mod url_page;

pub(super) use self::availability::{page_available, plugin_is_running};
pub(super) use self::bar::bar_view;
pub(super) use self::build::{build_app, build_page, build_page_item, build_panel_item};
pub(super) use self::label::{item_title, path_title};
pub(crate) use self::metadata::page_from_metadata;
pub(super) use self::metadata::{metadata_for_plugin, stored_item_with_title};
pub(super) use self::page_state::{load_failed_details, page_state};
pub(super) use self::tab::{is_web_page, placed_tab_ref};
pub(super) use self::url::{checked_plugin_path, is_https_url, page_url};

pub(crate) use self::compose::{compose_page, my_app_candidates, plugin_pages};
pub(crate) use self::rows::{
    AppRow, page_row, plugin_row, plugin_title_of, problem_badge, stored_or_placeholder,
};
pub(crate) use self::url_page::{build_url_page, stored_url_item};

pub(super) fn make_view(
    state: &PagesState,
    plugins: &PluginsViewModel,
    chat: &ChatViewModel,
    sync_stale: bool,
) -> PagesViewModel {
    let stack = state
        .stack
        .iter()
        .map(|item| OpenPage {
            tab: item.tab.clone(),
            page: build_page_item(state, item, plugins),
        })
        .collect();
    let main = PanelScope::Main;
    PagesViewModel {
        tab: state.tab.clone(),
        bar: bar_view(state, plugins, chat),
        stack,
        uninstalled: state.uninstalled.clone(),
        problem: state
            .problem
            .clone()
            .or_else(|| state.read_problem.clone())
            .or_else(|| {
                state
                    .action_problem
                    .as_ref()
                    .map(|(_, problem)| problem.clone())
            })
            .or_else(|| state.pins_problem.clone()),
        my_app_candidates: my_app_candidates(state, plugins),
        auto_add: state.config.auto_add,
        bot_pin_consents: state.bot_pin_consents.clone(),
        panel: main_panel(state, plugins),
        panel_candidates: plugin_pages(plugins, false)
            .filter(|candidate| {
                !state
                    .config
                    .panel
                    .iter()
                    .any(|entry| entry.tab == candidate.tab)
                    && !state
                        .bot_pins
                        .iter()
                        .any(|pin| pin.scope == main && pin.tab == candidate.tab)
            })
            .collect(),
        panel_selected: state.panel_selected.clone(),
        sync_stale,
        // 询问跟着页面走：页面不在了就不显示（state 里的清理由改动助手做）。
        media_prompt: state
            .media_prompt
            .as_ref()
            .map(|pending| wonton_protocol::TabMediaPrompt {
                plugin_id: pending.plugin_id.clone(),
                plugin_title: plugin_title_of(&pending.plugin_id, plugins),
                camera: pending.camera,
                microphone: pending.microphone,
            }),
    }
}
