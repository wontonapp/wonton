use std::time::Duration;

/// 网关管 Bot 发消息的数字（ADR-0045）。默认值按 ADR，核心的环境变量能改（见 `config.rs` 的 `send_limits`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendLimits {
    /// 每个 Bot 在每个房间每分钟最多发几条（`WONTON_BOT_MSG_PER_MINUTE`）。
    pub per_minute: u32,
    /// 令牌桶容量：可以突发多少条（`WONTON_BOT_MSG_BURST`）。
    pub burst: u32,
    /// 每个房间里，人上一次说话之后不同 Bot 之间最多来回几跳（`WONTON_BOT_MSG_HOP_LIMIT`）。
    pub hop_limit: u32,
    /// 房间多久没有消息就把跳数清零（`WONTON_BOT_MSG_IDLE_RESET_SECS`）。
    pub idle_reset: Duration,
}

impl Default for SendLimits {
    fn default() -> Self {
        Self {
            per_minute: 20,
            burst: 10,
            hop_limit: 20,
            idle_reset: Duration::from_secs(60 * 60),
        }
    }
}
