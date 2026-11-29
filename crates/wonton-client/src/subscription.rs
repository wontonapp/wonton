//! 各页面 ViewModel 的订阅：壳循环调用 `next()` 取最新值，不再需要时调用 `cancel()`。
//!
//! 订阅不持有任何原生对象，核心也不会回调原生代码，所以不存在跨语言的循环引用和重入。
//! 共用的等待、合并与取消机制在 [`updates`]，语义以
//! [`SessionListSubscription`] 上的说明为准；按页面分模块。

mod agent;
mod agent_stop;
mod chat;
mod home;
mod sessions;
mod shell;
mod unread;
mod updates;

pub use agent::{AgentChainsSubscription, AgentModelsSubscription};
pub use agent_stop::AgentStopSubscription;
pub use chat::{
    BotContactsSubscription, ChatSubscription, ComposerSubscription, ConfirmationsSubscription,
    TransfersSubscription,
};
pub use home::{
    ClientsDomainSubscription, FamilySubscription, FriendsSubscription, HomeSubscription,
    PeersSubscription, ServersSubscription,
};
pub use sessions::SessionListSubscription;
pub use shell::{
    AppLockSubscription, AppearanceSubscription, OnboardingSubscription, PagesSubscription,
    PluginsSubscription, SettingsSubscription, WidgetSnapshotSubscription,
};
pub use unread::UnreadSubscription;
