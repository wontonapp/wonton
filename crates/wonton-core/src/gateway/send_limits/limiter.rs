use std::sync::Mutex;

use axum::extract::Request;

use super::clock::{Clock, system_clock};
use super::counted::counted_send;
use super::edit::read_edit;
use super::identity::{CachedUser, Identity, bearer, hex, token_hash};
use super::limits::SendLimits;
use super::refusal::{HopLimitReached, Refused, hop_limited, rate_limited, with_the_stopped_bot};
use super::state::{BotSend, Decision, State};
use crate::matrix::{Matrix, MatrixError};

/// 一条数得上的、认得出 Bot 的 Bot 发送（第 8 块挂叫回标签用）：哪个房间、哪个 Bot、
/// 话题根（主时间线是没有话题的 `None`）。编辑不带——它不是新的一句话。
pub(crate) struct SentMessage {
    pub(crate) room: String,
    pub(crate) bot_user: String,
    pub(crate) thread: Option<String>,
}

/// Bot 发消息的频率和跳数。状态全在内存里。
pub struct SendLimiter {
    limits: SendLimits,
    now: Clock,
    state: Mutex<State>,
}

impl SendLimiter {
    pub fn new(limits: SendLimits) -> Self {
        Self::with_clock(limits, system_clock())
    }

    pub(crate) fn with_clock(limits: SendLimits, now: Clock) -> Self {
        Self {
            limits,
            now,
            state: Mutex::new(State::default()),
        }
    }

    pub(crate) fn hop_limit(&self) -> u32 {
        self.limits.hop_limit
    }

    /// 设备（人）在这个房间发了一条消息：跳数清零，重新计时。只对数得上的发送调用。
    pub(crate) fn device_sent(&self, room: &str) {
        self.reset(room);
    }

    /// 主人在“已停下”卡片上选了“继续”：同人说话一样清零。
    pub(crate) fn resume(&self, room: &str) {
        self.reset(room);
    }

    fn reset(&self, room: &str) {
        let now = (self.now)();
        let mut state = self.state.lock().expect("发送限制的锁");
        state.sweep(&self.limits, now);
        state.rooms.entry(room.to_owned()).or_default().reset(now);
    }

    /// Bot 入口的发送：数得上的请求先过频率和跳数，放行的原样返回（请求体读过一遍，原样装回）。
    /// 数得上的、认得出 Bot 的非编辑发送带回 [`SentMessage`]，给叫回标签用（第 8 块）。
    pub(crate) async fn check_bot_send(
        &self,
        req: Request,
        matrix: Option<&Matrix>,
    ) -> Result<(Request, Option<SentMessage>), Box<Refused>> {
        let Some((room, txn)) = counted_send(req.method(), req.uri().path()) else {
            return Ok((req, None));
        };
        // 没带访问令牌的请求不归这里管：上游照样会 401。
        let Some(token) = bearer(&req) else {
            return Ok((req, None));
        };
        let hash = token_hash(&token);
        let user = self.user_id(&token, hash, matrix).await;
        let (req, edit, thread) = read_edit(req).await?;
        let now = (self.now)();
        let bot = user.clone().unwrap_or_else(|| hex(&hash));
        let send = BotSend {
            hash,
            room: &room,
            txn: &txn,
            bot: &bot,
            user: user.as_deref(),
            edit,
        };
        let decision = {
            let mut state = self.state.lock().expect("发送限制的锁");
            state.decide(&self.limits, &send, now)
        };
        // 挂叫回标签的素材：认得出 Bot 的新消息（编辑不是新的一句话，也不带自己的话题根）。
        let sent = if let (Decision::Pass, false, Some(bot_user)) = (&decision, edit, &user) {
            Some(SentMessage {
                room: room.clone(),
                bot_user: bot_user.clone(),
                thread,
            })
        } else {
            None
        };
        match decision {
            Decision::Pass => Ok((req, sent)),
            Decision::RateLimited { retry_after_ms } => {
                tracing::info!(room = %room, retry_after_ms, "Bot 发消息太快，先挡住");
                Err(Box::new(Refused::plain(rate_limited(retry_after_ms))))
            }
            Decision::HopLimited {
                announce,
                bot_user_ids,
            } => {
                let event = HopLimitReached {
                    room_id: room,
                    bot_user_ids: with_the_stopped_bot(bot_user_ids, user),
                };
                tracing::warn!(
                    room = %event.room_id,
                    bots = ?event.bot_user_ids,
                    "几个 Bot 在一个房间里来回说得太多，已停下"
                );
                Err(Box::new(Refused {
                    response: hop_limited(),
                    stopped: announce.then_some(event),
                }))
            }
        }
    }

    /// 令牌是谁：先查缓存，没有就问 Tuwunel 的 `whoami`。取不到不挡消息。
    pub(crate) async fn user_id(
        &self,
        token: &str,
        hash: [u8; 32],
        matrix: Option<&Matrix>,
    ) -> Option<String> {
        match self.identify(token, hash, matrix).await {
            Identity::Bot(user) => Some(user),
            Identity::Unknown | Identity::Unavailable => None,
        }
    }

    /// 同 [`Self::user_id`]，但分开“令牌确实失效”（Tuwunel 认了，`whoami` 给了 401 或 403）和“问不到”
    /// （连不上、500、没接 Matrix）：前者是永久的，后者换个时间再来就有。
    pub(crate) async fn identify(
        &self,
        token: &str,
        hash: [u8; 32],
        matrix: Option<&Matrix>,
    ) -> Identity {
        let Some(matrix) = matrix else {
            return Identity::Unavailable;
        };
        {
            let mut state = self.state.lock().expect("发送限制的锁");
            if let Some(cached) = state.users.get_mut(&hash) {
                cached.last_used = (self.now)();
                return Identity::Bot(cached.user_id.clone());
            }
        }
        let user_id = match matrix.whoami(token).await {
            Ok(user_id) => user_id,
            // 401 是令牌不认了（吊销、停用、过期）；403 是 Tuwunel 认得请求、不认这个身份（账号被停用）——
            // 都是重试也一样，上游拿到的都是永久的 403。其余（连不上、5xx、应答不成样子）可能一问就好。
            Err(MatrixError::Rejected {
                status: 401 | 403, ..
            }) => {
                return Identity::Unknown;
            }
            Err(error) => {
                tracing::warn!(error = %error, "辨认 Bot 的访问令牌失败");
                return Identity::Unavailable;
            }
        };
        self.state.lock().expect("发送限制的锁").users.insert(
            hash,
            CachedUser {
                user_id: user_id.clone(),
                last_used: (self.now)(),
            },
        );
        Identity::Bot(user_id)
    }
}
