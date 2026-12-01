//! 用户操作分到各个作用域（ADR-0042）：这里是唯一的领域解包点。
//!
//! 本文件只留入口和子模块声明；各领域的操作按作用域分在 `dispatch/` 下，假数据入口的钩子在 `ui_fake.rs`。

#[cfg(feature = "ui-fake")]
use std::sync::atomic::Ordering;

use wonton_protocol::{Action, ClientsAction, TimelineAction};

use super::*;

mod agent;
mod bots;
mod chat;
mod home;
mod lifecycle;
mod pages;
mod plugins;
mod push;
mod session;
mod settings;
mod timeline;
mod ui_fake;

#[uniffi::export]
impl ClientCore {
    /// 处理一个操作。领域子枚举只在这里解包，运行时仍只有一个入口。
    pub fn dispatch(&self, action: Action) -> Result<(), CoreError> {
        // 发送（包括附件区整单）先停“正在输入”：假数据里发送被拒也算试过发送，所以要排在拒绝之前。
        if let Action::Timeline {
            action: TimelineAction::SendComposer { target, .. },
        } = &action
        {
            self.scope().chat.stop_typing(target);
        }
        #[cfg(feature = "ui-fake")]
        if self.ui_fake.load(Ordering::SeqCst) {
            return match action {
                Action::Pages { action } => self.dispatch_ui_fake(action),
                Action::Chat { action } => {
                    self.ui_fake_timelines.chat_action(&action);
                    self.dispatch_ui_fake_chat(action);
                    Ok(())
                }
                Action::Plugins { action } => self.dispatch_ui_fake_plugins(action),
                Action::Family { action } => {
                    self.dispatch_ui_fake_family(action);
                    Ok(())
                }
                // 假时间线（跳转、发字）和停止钮的假运行段都要看到同一个操作。发送的检查放在前面：
                // 先过发送的拒绝和附件区的检查：被拒的发送不进假时间线、不开假链，也不回显；收下了才记假时间线（发附言的顺带补一条）。
                Action::Timeline { action } => {
                    self.dispatch_ui_fake_composer(&action)?;
                    self.ui_fake_timelines.timeline_action(action.clone());
                    self.dispatch_ui_fake_timeline(action);
                    Ok(())
                }
                Action::Home { action } => {
                    self.dispatch_ui_fake_home(action);
                    Ok(())
                }
                Action::Agent { action } => {
                    self.dispatch_ui_fake_agent(action);
                    Ok(())
                }
                // 外观和语言全在本机，假数据下也要照实落盘，否则设置页点了没反应。
                Action::Settings { action } => self.settings_action(&self.scope(), action),
                _ => Ok(()),
            };
        }

        let scope = self.scope();
        match action {
            Action::Session { action } => self.session_action(action),
            Action::Home { action } => self.home_action(&scope, action),
            Action::Chat { action } => self.chat_action(&scope, action),
            Action::Bot { action } => self.bot_action(&scope, action),
            Action::Push { action } => self.push_action(&scope, action),
            Action::Plugins { action } => self.plugin_action(&scope, action),
            Action::Settings { action } => self.settings_action(&scope, action),
            Action::Onboarding { action } => scope.onboarding.dispatch(action),
            Action::Files { action } => scope.files.dispatch(action),
            Action::Pages { action } => self.page_action(&scope, action),
            Action::Peers { action } => scope.peers.dispatch(action),
            Action::BotContacts { action } => scope.bot_contacts.dispatch(action),
            Action::AgentModels { action } => scope.agent_models.dispatch(action),
            Action::Family { action } => scope.family.dispatch(action),
            Action::Friends { action } => scope.friends.dispatch(action),
            Action::Sharing { action } => self.dispatch_sharing(&scope, action),
            Action::Timeline { action } => self.timeline_action(&scope, action),
            Action::Agent { action } => self.agent_action(&scope, action),
            Action::Clients { action } => match action {
                // 公网访问的模块还没接；接上之前如实报还没就绪，不静默当成功。
                ClientsAction::RefreshDomain
                | ClientsAction::CancelDomain
                | ClientsAction::SelectDomainProvider { .. }
                | ClientsAction::SaveDomain { .. }
                | ClientsAction::RetryCertificate
                | ClientsAction::DismissDomainProblem => scope.clients_domain.dispatch(action),
                _ => Err(CoreError::NotReady {
                    reason: "clients module is not wired yet".into(),
                }),
            },
            Action::Media { action } => scope.media.dispatch(action),
        }
    }
}
