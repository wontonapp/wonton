//! 配对协议的线消息：[`PAIR_ALPN`] 上每条流一条 JSON 的 [`PairRequest`]，服务端回一条 [`PairResponse`]，
//! 拒绝时带上 [`RejectReason`]。消息都不超过 [`MAX_MESSAGE_LEN`] 字节。

use serde::{Deserialize, Serialize};
use wonton_protocol::{JoinOutcome, RoleDef};

use super::PairingSecret;

/// 配对协议的 ALPN，和隧道的 ALPN 挂在同一个 endpoint 上。协议不兼容地变化时升级末尾的版本号。
pub const PAIR_ALPN: &[u8] = b"wonton/pair/0";

/// 请求和响应的长度上限：服务端读到这么多还没结束就断开，未登记的设备占不了更多内存。
pub const MAX_MESSAGE_LEN: usize = 4096;

/// 设备经 [`PAIR_ALPN`] 发给服务端的请求。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PairRequest {
    /// 出示配对密钥，请服务端把本设备登记成主人的设备。
    Pair {
        secret: PairingSecret,
        /// 主人在设备列表里认它用，如“Alice 的 iPhone”。
        device_name: String,
    },
}

/// 服务端的回应。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum PairResponse {
    /// 已登记，可以用隧道的 ALPN 连接了。
    Paired,
    /// 这个码是加入别人家的邀请码，设备还没登记：管理员同意时服务端直接回 `Paired`，所以 `outcome` 只会是
    /// `Pending`、`Rejected`、`CodeUsed`。等 `Pending` 的人要用同一个码再发一次。
    Joining {
        outcome: JoinOutcome,
        /// 加入后拿到的角色，只在 `Pending` 时给。
        role: Option<RoleDef>,
        /// 邀请人的显示名，只在 `Pending` 时给；核心不知道时为空。
        #[serde(default)]
        invited_by: Option<String>,
    },
    Rejected {
        reason: RejectReason,
        /// 给人看的说明。
        message: String,
    },
}

/// 服务端拒绝配对的原因。App 按它提示主人该做什么。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    /// 服务端没有发过这个码。
    UnknownCode,
    /// 码过期了，要换一个新码。
    Expired,
    /// 码已经被别的设备用过；用它的那台设备重发是幂等的 `Paired`。
    Used,
    /// 这种码已经不能再用来配对，例如服务器上已经有配对的设备，首次配对码随之作废。
    Closed,
    /// 请求不合规（格式不对、太长）。
    BadRequest,
    /// 服务端自己出错了（例如设备登记表写不进去），稍后再试。
    ServerError,
    /// 比这个 App 新的服务端给出的原因。
    #[serde(other)]
    Other,
}
