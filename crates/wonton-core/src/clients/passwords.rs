//! Passwords used by third-party HTTP clients (ADR-0021).

mod create;
mod error;
mod lifecycle;
mod lookup;
mod read;
mod rules;
mod storage;
#[cfg(test)]
mod tests;
mod verify;

pub use error::PasswordError;

pub(crate) use rules::random_value;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;

/// 存放位置（相对核心数据目录）：0600 的 JSON，明文值主人能在 App 里看（ADR-0021「在 App 里」）。
pub(crate) const FILE_NAME: &str = "clients/passwords.json";

/// `per_client: false` 的唯一一条密码的记录 ID。
pub(crate) const SHARED_ID: &str = "shared";

/// 没经设备取值（主人令牌）时记的“设备”。
pub(crate) const OWNER_TOKEN: &str = "owner_token";

/// 一条密码在应用里的样子：已经换好，或者还有吊销/换值没完成。
///
/// 未完成时值照旧可用（[`PasswordStore::authenticate`] 不跳过它）：命令可能已经在应用里执行，
/// 这时当已吊销是错的。完成前重跑同一个操作，别的操作都不碰。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum State {
    /// 应用里就是 `value`。
    #[default]
    Ready,
    /// 换了值还没执行完；`next` 是核心生成的新值，`None` 时由下一次 `rotate` 从标准输出生成。
    PendingRotate {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<String>,
    },
    /// 吊销还没执行完；值还留着，重试成功才删。
    PendingRevoke,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    id: String,
    label: String,
    value: String,
    /// 建它的设备名，App 里显示用；不知道时为空。
    #[serde(default)]
    created_by_device: Option<String>,
    /// 建它的设备 ID；设备吊销按它连带（ADR-0046）。
    #[serde(default)]
    created_by: Option<String>,
    /// 看过它的设备 ID → 最近一次取值时间（Unix 毫秒）。
    #[serde(default)]
    viewed_by: BTreeMap<String, u64>,
    #[serde(default)]
    state: State,
    /// C16 的旧写法，读旧文件用；`true` 读回成 [`State::PendingRevoke`]，写出去不再带。
    #[serde(default, skip_serializing)]
    pending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct File {
    #[serde(default)]
    plugins: BTreeMap<String, Vec<Record>>,
    /// 成功发过一次密码的插件：入口在这些插件上才打得开（ADR-0021「入口的开关」）。
    #[serde(default)]
    issued: std::collections::BTreeSet<String>,
}

/// （插件，密码 ID）→ 吊销信号：吊销时置位，转发层据此断开已升级的连接（ADR-0021「吊销」）。
type Guards = Arc<Mutex<BTreeMap<(String, String), watch::Sender<bool>>>>;

/// 吊销不结束登录的应用留下的信号：发送者活着，已升级的连接就不会看到关闭。
type Lingering = Arc<Mutex<Vec<watch::Sender<bool>>>>;

#[derive(Clone)]
pub struct PasswordStore {
    path: PathBuf,
    state: Arc<Mutex<File>>,
    guards: Guards,
    lingering: Lingering,
}

#[derive(Debug, Clone)]
pub struct Created {
    pub id: String,
    pub value: String,
}

/// 一条密码的只读快照；状态机在锁外按它决定跑哪个命令。
#[derive(Debug, Clone)]
pub(crate) struct Snapshot {
    pub id: String,
    /// 只在测试里用来挑记录。
    #[cfg_attr(not(test), allow(dead_code))]
    pub label: String,
    pub value: String,
    pub state: State,
}

impl Record {
    fn snapshot(&self) -> Snapshot {
        Snapshot {
            id: self.id.clone(),
            label: self.label.clone(),
            value: self.value.clone(),
            state: self.state.clone(),
        }
    }
}
