//! 一次验证的状态、命令和取钥匙的计时参数。

use std::pin::Pin;
use std::time::Duration;

use futures_util::Stream;
use tokio::sync::mpsc;
use tokio::time::Instant;
use wonton_matrix::SelfVerification;
use wonton_protocol::VerificationFlow;

// 秘密 gossip 需要多个同步往返；30 秒覆盖正常交换，又不让缺密钥的设备一直显示恢复中。
pub(super) const KEYS_TIMEOUT: Duration = Duration::from_secs(30);
// 取钥匙期间再要几次缺的秘密：开始取后 1、3、7、15 秒（间隔翻倍），都在 KEYS_TIMEOUT 之内。验证完成时 SDK 要的那一次
// 可能比对方把本机记成“已验证”早到，被对方直接丢掉（ADR-0046）；正常 0.1–0.3 秒就取齐，用不到第一次。
pub(super) const FIRST_ASK: Duration = Duration::from_secs(1);
// 期限过了还缺秘密时，从这一档起接着再要，每要一次翻倍、封顶 `LATE_ASK_MAX`：秘密多半还等在对方那里，
// 只是请求在对方认出本机之前被丢了。翻倍是为了别让停在“没取全”的页面一直敲服务端。
pub(super) const LATE_ASK: Duration = Duration::from_secs(5);
pub(super) const LATE_ASK_MAX: Duration = Duration::from_secs(60);

pub(in crate::chat) type Changes =
    Pin<Box<dyn Stream<Item = wonton_matrix::Result<VerificationFlow>> + Send>>;

pub(in crate::chat) struct Control {
    pub(in crate::chat) commands: mpsc::UnboundedSender<Command>,
    pub(in crate::chat) starting: bool,
    pub(in crate::chat) operating: bool,
}

#[derive(Clone, Copy)]
pub(in crate::chat) enum Operation {
    Accept,
    Confirm,
    Mismatch,
    Cancel,
}

pub(in crate::chat) enum Command {
    Start(String),
    Operate(String, Operation),
    /// 主人选了“手边没有别的设备”（ADR-0087）：取消进行中的确认，连同交接一起从快照里拿掉。
    Skip,
}

pub(in crate::chat) struct Flow {
    pub(in crate::chat) verification: SelfVerification,
    pub(in crate::chat) changes: Changes,
    pub(in crate::chat) keys_deadline: Option<Instant>,
    /// 这次取钥匙已经再要过几次缺的秘密，见 [`super::keys::ask_again`]。
    pub(in crate::chat) asked: u32,
    /// 下一次再要缺的秘密的时间。
    pub(in crate::chat) next_ask: Option<Instant>,
    /// 期限到了仍缺，已经以 `KeysMissing` 结束、还在等迟到的秘密。等到就改成完成。
    pub(in crate::chat) late: bool,
    /// 期限过后又要过几次，决定下一次的间隔（见 [`LATE_ASK`]）。
    pub(in crate::chat) late_asked: u32,
    pub(in crate::chat) finished: bool,
    /// 交接中的新设备发出请求后，到这时还没人接就告诉主人（[`super::super::handoff::ANSWER_WAIT`]）。
    pub(in crate::chat) answer_by: Option<Instant>,
}
