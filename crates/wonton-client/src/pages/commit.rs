//! 一次写入的提交：读输入、刷新、落盘、补写账号数据、发布。

use super::*;

impl PagesLink {
    pub(super) fn inputs(&self) -> (PluginsViewModel, HomeViewModel, Vec<BotView>) {
        // 持有身份快照时只取同源列表，Home 与插件观察者的发布先后不影响页面归属。
        let home = self.home.borrow();
        let plugins = self.plugins.view_for_server(home.server_id.as_deref());
        let bots = if matches!(home.status, HomeStatus::Connected) {
            self.chat.borrow().bots.clone()
        } else {
            Vec::new()
        };
        (plugins, home.clone(), bots)
    }

    /// 本机配置文件读不了期间被修复：重读并清掉问题。返回刚恢复，调用方据此把这份配置
    /// 补写进账号数据——对账时因读取失败跳过了那次写回（sync.rs 的 reconcile），不补的话
    /// 另一台设备之后发布的配置会覆盖本机修好的文件。
    fn reload_config_if_recovered(&self, state: &mut PagesState) -> bool {
        if state.read_problem.is_none() || std::fs::symlink_metadata(&self.path).is_err() {
            return false;
        }
        let Ok(config) = read_file(&self.path) else {
            return false;
        };
        state.config = config;
        state.read_problem = None;
        true
    }

    /// 落了盘的配置往账号数据补一份：有会话就交给它推。`mark_dirty` 只给恢复路径：
    /// 账号数据漏掉了修好的这份，会话没就绪也要先记下；普通的首次初始化照旧等会话就绪，
    /// 不然 reconcile 会把本机默认值推上去，盖掉另一台设备已有的配置。
    /// 就绪分支里无条件置脏：推送失败时 push_layout 不清它（sync.rs 只在成功时清），
    /// 重连对账才不会拿服务器旧配置盖掉本机落盘的新入口。
    fn push_layout_if_ready(&self, state: &PagesState, mark_dirty: bool) {
        let settings = state.config.layout();
        if mark_dirty {
            self.dirty.store(true, Ordering::SeqCst);
        }
        let session = self.session.borrow().clone();
        if let Some(session) = session
            && self.layout_ready.load(Ordering::SeqCst)
        {
            self.dirty.store(true, Ordering::SeqCst);
            let weak = lock(&self.weak).clone();
            self.runtime.spawn(async move {
                if let Some(link) = weak.upgrade() {
                    link.push_layout(&session, settings).await;
                }
            });
        }
    }

    pub(super) fn recompute(&self) {
        let _writing = lock(&self.writing);
        let (plugins, home, bots) = self.inputs();
        let mut state = lock(&self.state).clone();
        let recovered = self.reload_config_if_recovered(&mut state);
        bot::replace_bots(&mut state, bots);
        // 恢复的文件属于当前服务器才补写：换服务器、首次配对的对账照旧收服务器的配置。
        // 不能再加“refreshed 为假”——恢复顺带刷新了标题/图标、清了已卸载的行或自动加入了
        // 新插件时 refreshed 也为真，漏置脏会让重连对账拿服务器旧配置盖掉修好的文件。
        let own = recovered && state.config.server_id == home.server_id;
        let refreshed = refresh_state(&mut state, &plugins, &home);
        let config_changed = refreshed || recovered;
        if config_changed && state.read_problem.is_none() {
            let persisted = match persist(&self.path, &state.config) {
                Ok(()) => {
                    state.problem = None;
                    true
                }
                Err(error) => {
                    state.problem = Some(storage_problem(&error));
                    false
                }
            };
            // 新装自动加入、卸载清行、刚修复的配置都走这里：本机落了盘，接着写账号数据（和 config_change 同一条路），
            // 不然另一台设备收不到，下次收账号数据还会把这里的改动冲掉。
            if persisted {
                self.push_layout_if_ready(&state, own);
            }
        }
        self.remove_uninstalled_room_pages(&mut state);
        // 断线时账号数据读不了：配置用本机缓存照常显示（不弹窗、不打断），只标“可能不是最新的”，
        // 重连对账成功后清（盲测 bug #8）。只在有缓存内容时标，空列表不提示。
        // 先判断再写，防止 send_replace 通知又触发 recompute 的自激循环。
        if matches!(home.status, HomeStatus::Disconnected { .. })
            && !state.config.my_apps.is_empty()
            && self.sync_problem.borrow().is_none()
        {
            self.sync_problem.send_replace(Some(l10n!(
                CATALOG,
                language(),
                "panel-sync-failed-read"
            )));
        }
        clear_gone_prompt(&mut state);
        widget::clear_closed(&mut state);
        let sync_stale = self.sync_problem.borrow().is_some();
        let view = make_view(&state, &plugins, &self.chat.borrow(), sync_stale);
        *lock(&self.state) = state;
        self.publish(view, &plugins);
    }

    pub(super) fn config_change<F>(&self, change: F) -> Result<(), CoreError>
    where
        F: FnOnce(&mut PagesState, &PluginsViewModel) -> Result<(), CoreError>,
    {
        self.config_change_with(false, change)
    }

    /// 动作返回失败也要把改动后的展示状态发布出去的变体：只给改展示标志的动作用（`bar_full`）。
    pub(super) fn config_change_commit_on_error<F>(&self, change: F) -> Result<(), CoreError>
    where
        F: FnOnce(&mut PagesState, &PluginsViewModel) -> Result<(), CoreError>,
    {
        self.config_change_with(true, change)
    }

    fn config_change_with<F>(&self, commit_on_error: bool, change: F) -> Result<(), CoreError>
    where
        F: FnOnce(&mut PagesState, &PluginsViewModel) -> Result<(), CoreError>,
    {
        let _writing = lock(&self.writing);
        let (plugins, home, bots) = self.inputs();
        let previous = lock(&self.state).clone();
        let mut state = previous.clone();
        self.reload_config_if_recovered(&mut state);
        if let Some(problem) = &state.read_problem {
            return Err(CoreError::Storage {
                reason: problem.message.clone(),
            });
        }
        bot::replace_bots(&mut state, bots);
        refresh_state(&mut state, &plugins, &home);
        if let Err(error) = change(&mut state, &plugins) {
            if commit_on_error {
                ensure_stack(&mut state, &plugins);
                clear_gone_prompt(&mut state);
                widget::clear_closed(&mut state);
                let sync_stale = self.sync_problem.borrow().is_some();
                let view = make_view(&state, &plugins, &self.chat.borrow(), sync_stale);
                *lock(&self.state) = state;
                self.publish(view, &plugins);
            }
            return Err(error);
        }
        ensure_stack(&mut state, &plugins);
        if let Err(error) = persist(&self.path, &state.config) {
            let mut failed = previous;
            bot::replace_bots(&mut failed, state.bots.clone());
            failed.problem = Some(storage_problem(&error));
            let sync_stale = self.sync_problem.borrow().is_some();
            let view = make_view(&failed, &plugins, &self.chat.borrow(), sync_stale);
            *lock(&self.state) = failed;
            self.publish(view, &plugins);
            return Err(error);
        }
        state.problem = None;
        state.read_problem = None;
        clear_gone_prompt(&mut state);
        widget::clear_closed(&mut state);
        let sync_stale = self.sync_problem.borrow().is_some();
        let view = make_view(&state, &plugins, &self.chat.borrow(), sync_stale);
        let settings = state.config.layout();
        *lock(&self.state) = state;
        self.publish(view, &plugins);
        // 本机落了盘，接着写账号数据；写不上不回滚，原因进 problem（失败即停，不说成功）。
        self.dirty.store(true, Ordering::SeqCst);
        let session = self.session.borrow().clone();
        if let Some(session) = session
            && self.layout_ready.load(Ordering::SeqCst)
        {
            let weak = lock(&self.weak).clone();
            self.runtime.spawn(async move {
                if let Some(link) = weak.upgrade() {
                    link.push_layout(&session, settings).await;
                }
            });
        }
        Ok(())
    }

    pub(super) fn runtime_change<F>(&self, change: F) -> Result<(), CoreError>
    where
        F: FnOnce(&mut PagesState, &PluginsViewModel) -> Result<(), CoreError>,
    {
        let _writing = lock(&self.writing);
        let (plugins, home, bots) = self.inputs();
        let mut state = lock(&self.state).clone();
        let recovered = self.reload_config_if_recovered(&mut state);
        bot::replace_bots(&mut state, bots);
        // 与 recompute 同一个判断：恢复的文件属于当前服务器就补写，refreshed 顺带为真不豁免。
        let own = recovered && state.config.server_id == home.server_id;
        let refreshed = refresh_state(&mut state, &plugins, &home);
        let config_changed = refreshed || recovered;
        change(&mut state, &plugins)?;
        ensure_stack(&mut state, &plugins);
        if config_changed && state.read_problem.is_none() {
            match persist(&self.path, &state.config) {
                Ok(()) => {
                    state.problem = None;
                    // 刚恢复时这里补的是对账（reconcile）因读取失败跳过的账号数据写回；
                    // 普通动作不改配置时 config_changed 为 false，不会推。
                    self.push_layout_if_ready(&state, own);
                }
                Err(error) => state.problem = Some(storage_problem(&error)),
            }
        }
        clear_gone_prompt(&mut state);
        widget::clear_closed(&mut state);
        let sync_stale = self.sync_problem.borrow().is_some();
        let view = make_view(&state, &plugins, &self.chat.borrow(), sync_stale);
        *lock(&self.state) = state;
        self.publish(view, &plugins);
        Ok(())
    }

    /// 只给测试读：落了盘、还没写进账号数据的改动还在不在。
    #[cfg(feature = "test-hooks")]
    pub(crate) fn test_dirty(&self) -> bool {
        self.dirty.load(Ordering::SeqCst)
    }
}
