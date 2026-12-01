//! “等你确认”列表的响应体。

use serde::{Deserialize, Serialize};

use super::card::ConfirmationCard;

/// `GET /_wonton/api/confirmations` 的响应（[`crate::CONFIRMATIONS_PATH`]）。只列请求者自己的卡片（ADR-0045）。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmationList {
    /// 等回答的，最早到期的在前。
    pub confirmations: Vec<ConfirmationCard>,
    /// 结束不到 24 小时的，最近结束的在前。
    #[serde(default)]
    pub finished: Vec<ConfirmationCard>,
    /// 列表的版本，任何一张卡片或联系人请求变了就变大；下次带 `after=<revision>` 长轮询。核心重启后从头数：`after` 比当前的大时
    /// 核心立即返回，客户端见到变小就当成新的列表。
    #[serde(default)]
    pub revision: u64,
    /// 等这个人处理的联系人请求（ADR-0045、ADR-0050），最早收到的在前。不是卡片：不过期，用联系人的接口处理；
    /// 变了也算列表变了（`revision` 变大）。
    #[serde(default)]
    pub contact_requests: Vec<crate::PendingContactRequest>,
}
