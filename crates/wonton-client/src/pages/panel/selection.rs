//! 面板里正在看哪一页，以及页面挂的红点。

use super::list::not_in_panel;
use super::*;

impl PagesLink {
    /// 记下面板在看哪一页（本机，下次拉开还是它），并清掉这一页的红点。
    pub(in crate::pages) fn select_panel_page(
        &self,
        scope: PanelScope,
        tab: TabRef,
    ) -> Result<(), CoreError> {
        let seen_tab = tab.clone();
        self.runtime_change(|state, _| {
            let placed = PlacedTab::Panel {
                scope: scope.clone(),
                tab: tab.clone(),
            };
            state.attention.remove(&placed);
            if let Some(pin) = state
                .bot_pins
                .iter_mut()
                .find(|pin| pin.scope == scope && pin.tab == tab)
            {
                pin.attention = false;
            }
            match scope {
                PanelScope::Main => state.panel_selected = Some(tab),
                PanelScope::Room { ref room_id } => {
                    let room = state.rooms.get_mut(room_id).ok_or_else(not_in_panel)?;
                    room.selected = Some(tab);
                }
            }
            Ok(())
        })?;
        let seen = {
            let state = lock(&self.state);
            state
                .bot_pins
                .iter()
                .find(|pin| pin.scope == scope && pin.tab == seen_tab)
                .map(|pin| pin.id.clone())
        };
        if let Some(id) = seen {
            let weak = lock(&self.weak).clone();
            self.runtime.spawn(async move {
                if let Some(link) = weak.upgrade() {
                    let _ = link.seen_bot_pin(&id).await;
                }
            });
        }
        Ok(())
    }

    /// 页面要求关注（红点）。只有面板里的实例有红点可挂；翻到那页时壳发 SelectPanelPage 清掉。
    pub(crate) fn set_attention(
        &self,
        placed: PlacedTab,
        attention: bool,
    ) -> Result<(), CoreError> {
        if !matches!(placed, PlacedTab::Panel { .. }) {
            return Err(invalid(&l10n!(
                CATALOG,
                language(),
                "panel-attention-panel-only"
            )));
        }
        self.runtime_change(|state, _| {
            if !state_has_page(state, &placed) {
                return Err(invalid(&l10n!(
                    CATALOG,
                    language(),
                    "tabs-bridge-page-not-open"
                )));
            }
            if attention {
                state.attention.insert(placed);
            } else {
                state.attention.remove(&placed);
            }
            Ok(())
        })
    }
}
