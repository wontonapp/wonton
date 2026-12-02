//! 家外的人要加管理员批的成员时，邀请在 Tuwunel 那里就被 MSC4155 挡住（[`crate::matrix::invite_filter`]），
//! 核心看不到，成员也收不到审批。服务器名上的公开落地页补这条路：外人填自己的 Matrix ID 和对方，
//! 核心开一张管理员卡片；同意了就把这个人记进对方的 `allowed_users`，他重新发一次邀请就能进来。
//! 只服务“要管理员批”（`AskAdmin`）的角色：能自己加好友的让直接发邀请，不能加的回 409 让管理员邀请。
//!
//! 页面只用 `Host`（[`super::entry_federation`]，server_name 的入口），不需要账号和设备。公网页面，挡滥用靠
//! “同一个（对方，发起人）只留一条”和总条数上限；结果存在内存里，核心重启就没了（同卡片）。
//!
//! | 方法 | 路径 | 说明 |
//! | --- | --- | --- |
//! | GET | `/`、`/_wonton/friend-request` | 表单，`?to=` 预填对方 |
//! | POST | `/_wonton/friend-request` | 交请求，303 到这条请求的进度页 |
//! | GET | `/_wonton/friend-request/{id}` | 进度页，等的时候每几秒自己刷新 |

use serde::Deserialize;

mod approve;
mod check;
mod draft;
mod entry;
mod form;
mod respond;
mod status;
mod store;
mod submit;

#[derive(Deserialize)]
pub struct Submission {
    #[serde(default)]
    pub(super) user_id: String,
    #[serde(default)]
    pub(super) to: String,
}

#[derive(Deserialize)]
pub struct Prefill {
    #[serde(default)]
    pub(super) to: String,
}

pub(in crate::gateway) use entry::{is_public, request};
pub(crate) use store::Requests;
