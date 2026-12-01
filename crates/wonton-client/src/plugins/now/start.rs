//! 一键安装、升级的入口：取预览，交给确认页或直接开始。

use std::sync::Arc;

use wonton_l10n::l10n;
use wonton_protocol::{
    CoreError, InstallPreview, PluginProblem, PluginTask, PluginTaskState, SecretValues,
    StoreConfirmation,
};

use super::super::PluginsLink;
use super::super::api::SOURCE_TIMEOUT;
use super::super::tasks::problem;
use super::confirm::needs_confirmation;
use super::updatable::{store_item, store_items};
use crate::l10n::{CATALOG, language};

impl PluginsLink {
    /// `InstallNow`：商店列表或详情页点了“获取”。
    pub(crate) fn install_now(self: &Arc<Self>, source: String) -> Result<(), CoreError> {
        let view = self.view.borrow();
        let id = store_items(&view)
            .find(|item| item.source == source)
            .map(|item| item.id.clone());
        drop(view);
        if self.now_in_flight(id.as_deref().unwrap_or(&source)) {
            return Ok(());
        }
        self.begin_pending(id.as_deref().unwrap_or(&source));
        let link = self.clone();
        self.runtime.spawn(async move {
            let preview = link.preview_for_install(&source).await;
            link.settle_now(id, preview, false).await;
        });
        Ok(())
    }

    /// `UpgradeNow`：列表行尾或详情页点了“更新”。
    pub(crate) fn upgrade_now(self: &Arc<Self>, plugin_id: String) -> Result<(), CoreError> {
        if self.now_in_flight(&plugin_id) {
            return Ok(());
        }
        self.begin_pending(&plugin_id);
        let link = self.clone();
        self.runtime.spawn(async move {
            let preview = link.preview_for_upgrade(&plugin_id).await;
            link.settle_now(Some(plugin_id), preview, true).await;
        });
        Ok(())
    }

    async fn preview_for_install(&self, source: &str) -> Result<InstallPreview, PluginProblem> {
        let api = self.api()?;
        let mut preview: InstallPreview = api
            .post(
                &["plugins", "preview"],
                &wonton_protocol::InstallSource {
                    source: source.to_owned(),
                },
                SOURCE_TIMEOUT,
            )
            .await?;
        self.install_providers(&mut preview)
            .await
            .map_err(problem)?;
        Ok(preview)
    }

    pub(super) async fn preview_for_upgrade(
        &self,
        id: &str,
    ) -> Result<InstallPreview, PluginProblem> {
        let api = self.api()?;
        api.post(
            &["plugins", id, "upgrade", "preview"],
            &serde_json::json!({}),
            SOURCE_TIMEOUT,
        )
        .await
    }

    /// 预览取回来了：要么直接开始，要么请主人拿主意；取不到就是一次失败的任务，行尾回到“更新”或“获取”。
    async fn settle_now(
        self: &Arc<Self>,
        key: Option<String>,
        preview: Result<InstallPreview, PluginProblem>,
        upgrade: bool,
    ) {
        if let Some(key) = &key {
            self.finish_pending(key);
        }
        match preview {
            Ok(preview) if needs_confirmation(&preview, upgrade) => {
                let confirmation = if upgrade {
                    StoreConfirmation::Upgrade { preview }
                } else {
                    StoreConfirmation::Install { preview }
                };
                self.offer_confirmation(confirmation);
            }
            Ok(preview) => {
                let started = if upgrade {
                    self.upgrade(preview, SecretValues::new(), Default::default())
                } else {
                    self.install(preview, SecretValues::new(), Default::default())
                };
                if let Err(error) = started {
                    // 预览来自家里服务器，总有来源；还剩“同一个插件已有任务在跑”（连点），那条任务就是反馈。
                    if !matches!(error, CoreError::NotReady { .. }) {
                        tracing::warn!(%error, "{}", l10n!(CATALOG, language(), "plugin-now-start-failed", error = error.to_string()));
                    }
                }
            }
            Err(problem) => self.now_failed(key, problem, upgrade),
        }
    }

    /// 取预览失败：留一条失败的任务，行下面一行红字配“重试”，按钮回到“更新”或“获取”。
    pub(in crate::plugins) fn now_failed(
        &self,
        key: Option<String>,
        problem: PluginProblem,
        upgrade: bool,
    ) {
        let id = key.unwrap_or_else(|| "store".to_owned());
        let (title, icon) = self.display_of(&id);
        self.view.send_modify(|view| {
            view.tasks
                .retain(|task| !(task.id == id && !task.state.in_progress()));
            view.tasks.push(PluginTask {
                title,
                icon,
                operation: if upgrade {
                    wonton_protocol::PluginOperation::Upgrade
                } else {
                    wonton_protocol::PluginOperation::Install
                },
                state: PluginTaskState::Failed {
                    reason: problem.reason,
                    message: problem.message,
                },
                install_progress: None,
                waiting_for_connection: false,
                added_tools: None,
                dependents: Vec::new(),
                id,
            });
            Self::derive(view);
        });
    }

    /// 商店列表里认得出的插件用它的标题和图标，认不出的用来源。
    fn display_of(&self, id: &str) -> (String, Option<wonton_protocol::PluginIcon>) {
        let view = self.view.borrow();
        if let Some(updatable) = view.updatable.iter().find(|item| item.plugin_id == id) {
            return (updatable.title.clone(), updatable.icon.clone());
        }
        if let Some(item) = store_item(&view, id) {
            return (item.title.clone(), item.icon.clone());
        }
        (id.to_owned(), None)
    }
}
