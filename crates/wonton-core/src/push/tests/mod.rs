//! 推送代理的行为测试：推送服务的替身是一个真实的 HTTP 服务（只在测试里），用设备的私钥解开它收到的推送。
//!
//! 夹具在 [`common`]，用例按行为分在子模块。

mod common;
/// 确认卡片只到收件人的设备；收件人没有设备时如实失败。
mod confirmations;
/// 推送发到哪些设备：未知 pushkey、已吊销设备、410 和只有计数的不发。
mod delivery;
/// 推送按 RFC 8291 加密：设备解得开，推送服务只看到密文。
mod encryption;
/// 推送服务暂时出错时让 Tuwunel 重试，明确拒绝时不重试。
mod failures;
/// 密文的形状：正文截断、名字先丢、附件只带类型和文件名。
mod payload;
/// 推送登记跨重启保留、换推送地址不改 pushkey；非法订阅拒绝。
mod registrations;
