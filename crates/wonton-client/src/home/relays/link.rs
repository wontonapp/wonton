//! 读写流程：读、改、存、丢的入口，在途请求的作废，以及请求要用的核心地址和本地代理。

use std::sync::Arc;

use reqwest::Method;
use wonton_protocol::{
    CoreError, RelaySettingsAction, RelaySettingsPhase, RelaySettingsUpdate, RelaySettingsView,
};

use super::super::HomeLink;
use super::request::{PATH, call};
use super::{
    RelaysState, Target, add, apply_snapshot, fail_load, l10n_text, move_entry, not_ready, remove,
    set_n0, update, update_from,
};

impl HomeLink {
    /// `HomeAction::RelaySettings` 的入口：读、改、存、丢都在这里，壳只发操作。
    pub(crate) fn relay_settings(
        self: &Arc<Self>,
        action: RelaySettingsAction,
    ) -> Result<(), CoreError> {
        match action {
            RelaySettingsAction::Refresh => {
                self.refresh_relays();
                Ok(())
            }
            RelaySettingsAction::Add {
                url,
                token,
                quic_port,
                tier,
            } => self.edit_relays(|view| add(view, url, token, quic_port, tier)),
            RelaySettingsAction::Update {
                url,
                token,
                quic_port,
                tier,
            } => self.edit_relays(|view| update(view, url, token, quic_port, tier)),
            RelaySettingsAction::Remove { url } => self.edit_relays(|view| remove(view, url)),
            RelaySettingsAction::Move { url, tier, before } => {
                self.edit_relays(|view| move_entry(view, url, tier, before))
            }
            RelaySettingsAction::SetN0 { on } => self.edit_relays(|view| set_n0(view, on)),
            RelaySettingsAction::Save => self.save_relays(),
            RelaySettingsAction::Discard => self.discard_relays(),
        }
    }

    /// 正在保存时读不进来：要交出去的那份表正在路上，替换掉本机这份只会让两边对不上。
    /// 还没配对、还没连上时把原因挂在 `load_problem` 上，不进后台任务。
    fn refresh_relays(self: &Arc<Self>) {
        if self.view().relays.phase == Some(RelaySettingsPhase::Saving) {
            return;
        }
        let target = match self.relay_target() {
            Ok(target) => target,
            Err(reason) => {
                self.view
                    .send_modify(|view| fail_load(&mut view.relays, reason));
                return;
            }
        };
        let epoch = {
            let mut state = self.lock_relays();
            state.epoch += 1;
            state.epoch
        };
        self.view.send_modify(|view| {
            view.relays.phase = Some(RelaySettingsPhase::Loading);
            view.relays.load_problem = None;
        });
        self.runtime.spawn(self.clone().load_relays(target, epoch));
    }

    async fn load_relays(self: Arc<Self>, target: Target, epoch: u64) {
        let result = call(Method::GET, target, None).await;
        let mut state = self.lock_relays();
        if state.epoch != epoch {
            return;
        }
        match result {
            Ok(snapshot) => {
                state.snapshot = Some(snapshot.clone());
                self.view
                    .send_modify(|view| apply_snapshot(&mut view.relays, &snapshot));
            }
            Err(reason) => self
                .view
                .send_modify(|view| fail_load(&mut view.relays, reason)),
        }
    }

    /// 在一份本地副本上改一步。改完置为可保存（`dirty`），清掉上一次保存的失败。
    ///
    /// 只有改成功才作废在途的读；改失败（比如地址不合法）时保留它，免得表卡在 `Loading`。
    pub(crate) fn edit_relays(
        self: &Arc<Self>,
        edit: impl FnOnce(&mut RelaySettingsView) -> Result<(), CoreError>,
    ) -> Result<(), CoreError> {
        let mut state = self.lock_relays();
        if self.view().relays.phase == Some(RelaySettingsPhase::Saving) {
            return Err(not_ready("relays-busy"));
        }
        let mut outcome = Ok(());
        self.view.send_modify(|view| {
            outcome = edit(&mut view.relays);
            if outcome.is_ok() {
                let relays = &mut view.relays;
                relays.phase = Some(RelaySettingsPhase::Ready);
                relays.dirty = true;
                relays.load_problem = None;
                relays.save_problem = None;
            }
        });
        if outcome.is_ok() {
            state.epoch += 1;
        }
        outcome
    }

    /// 把整张表交给核心。交出去的是发起这一刻的那一份；回来之前不许再改、也不许再存。
    pub(crate) fn save_relays(self: &Arc<Self>) -> Result<(), CoreError> {
        {
            let view = self.view();
            // 还没从核心取到过表时保存会把服务端的表清空。
            if view.relays.phase.is_none() {
                return Err(not_ready("relays-not-loaded"));
            }
        }
        let target = self
            .relay_target()
            .map_err(|reason| CoreError::NotReady { reason })?;
        let (epoch, update) = {
            let mut state = self.lock_relays();
            let view = self.view();
            let relays = &view.relays;
            if relays.phase == Some(RelaySettingsPhase::Saving) {
                return Err(not_ready("relays-busy"));
            }
            if relays.locked_by_env {
                return Err(not_ready("relays-locked"));
            }
            // 一次都没成功取到过表时 entries 是空的，交上去等于把服务端由内置和签名列表来的项全删了。
            if state.snapshot.is_none() {
                return Err(not_ready("relays-not-loaded"));
            }
            state.epoch += 1;
            (state.epoch, update_from(relays))
        };
        self.view.send_modify(|view| {
            view.relays.phase = Some(RelaySettingsPhase::Saving);
            view.relays.save_problem = None;
        });
        self.runtime
            .spawn(self.clone().put_relays(target, update, epoch));
        Ok(())
    }

    async fn put_relays(self: Arc<Self>, target: Target, update: RelaySettingsUpdate, epoch: u64) {
        let result = call(Method::PUT, target, Some(&update)).await;
        let mut state = self.lock_relays();
        if state.epoch != epoch {
            return;
        }
        match result {
            Ok(snapshot) => {
                state.snapshot = Some(snapshot.clone());
                self.view
                    .send_modify(|view| apply_snapshot(&mut view.relays, &snapshot));
            }
            // 改动留着，主人修好原因可以直接再存。
            Err(reason) => self.view.send_modify(|view| {
                let relays = &mut view.relays;
                relays.phase = Some(RelaySettingsPhase::Failed {
                    reason: Some(reason.clone()),
                });
                relays.save_problem = Some(reason);
            }),
        }
    }

    /// 丢掉没保存的修改，回到核心最近给的那一份；一份都没拿到过就回到空表。
    fn discard_relays(self: &Arc<Self>) -> Result<(), CoreError> {
        if self.view().relays.phase == Some(RelaySettingsPhase::Saving) {
            return Err(not_ready("relays-busy"));
        }
        let mut state = self.lock_relays();
        state.epoch += 1;
        let snapshot = state.snapshot.clone();
        self.view.send_modify(|view| match snapshot {
            Some(snapshot) => apply_snapshot(&mut view.relays, &snapshot),
            None => view.relays = RelaySettingsView::default(),
        });
        Ok(())
    }

    pub(crate) fn lock_relays(&self) -> std::sync::MutexGuard<'_, RelaysState> {
        self.relays
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 请求要用的核心地址和本地代理；缺一个都说明现在发不出去。
    fn relay_target(&self) -> Result<Target, String> {
        let base = self
            .core_url()
            .ok_or_else(|| l10n_text("relays-not-paired"))?;
        let proxy = self
            .view()
            .proxy
            .ok_or_else(|| l10n_text("relays-not-connected"))?;
        Ok(Target {
            url: base.join(PATH).expect("fixed relays path always joins"),
            proxy,
        })
    }
}
