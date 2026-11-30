use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::time::Duration;

use super::identity::CachedUser;
use super::limits::SendLimits;

/// 每个（令牌哈希，房间）记多少条发过的 txn：SDK 的重试都在几秒内，64 条绰绰有余。
const TXN_RING: usize = 64;

/// 多久扫一遍把没动的条目清掉；条目闲置 [`SendLimits::idle_reset`] 后，用到时也会就地清零。
const SWEEP_EVERY: Duration = Duration::from_secs(60);

/// 一次频率和跳数的判断。
pub(super) enum Decision {
    /// 放行（含同一个 txn 的重发，那条不算新的）。
    Pass,
    RateLimited {
        retry_after_ms: u64,
    },
    /// 跳数到顶；`announce` 只在一个回合的第一次为真，事件就发一次。
    HopLimited {
        announce: bool,
        bot_user_ids: Vec<String>,
    },
}

pub(super) struct Bucket {
    tokens: f64,
    last: u64,
    txns: TxnRing,
}

#[derive(Default)]
struct TxnRing {
    queue: VecDeque<String>,
    seen: HashSet<String>,
}

impl TxnRing {
    fn has(&self, txn: &str) -> bool {
        self.seen.contains(txn)
    }

    fn record(&mut self, txn: &str) {
        if self.queue.len() >= TXN_RING
            && let Some(oldest) = self.queue.pop_front()
        {
            self.seen.remove(&oldest);
        }
        if self.seen.insert(txn.to_owned()) {
            self.queue.push_back(txn.to_owned());
        }
    }
}

/// 一个房间的跳数：人上一次说话之后不同 Bot 之间来回了几跳，上一条（不算编辑的）Bot 消息是谁发的，和这个
/// 回合里在说话的 Bot。
#[derive(Default)]
pub(super) struct RoomRun {
    hop: u32,
    last_message: u64,
    fired: bool,
    last_bot: Option<String>,
    bots: BTreeSet<String>,
}

impl RoomRun {
    /// 人说了话，或房间闲置够了：从头来。
    pub(super) fn reset(&mut self, now: u64) {
        *self = Self {
            last_message: now,
            ..Self::default()
        };
    }
}

#[derive(Default)]
pub(super) struct State {
    pub(super) buckets: HashMap<([u8; 32], String), Bucket>,
    pub(super) rooms: HashMap<String, RoomRun>,
    pub(super) users: HashMap<[u8; 32], CachedUser>,
    pub(super) last_sweep: u64,
}

impl State {
    pub(super) fn sweep(&mut self, limits: &SendLimits, now: u64) {
        if now.saturating_sub(self.last_sweep) < SWEEP_EVERY.as_millis() as u64 {
            return;
        }
        self.last_sweep = now;
        let idle = limits.idle_reset.as_millis() as u64;
        self.buckets
            .retain(|_, bucket| now.saturating_sub(bucket.last) < idle);
        self.rooms
            .retain(|_, run| now.saturating_sub(run.last_message) < idle);
        self.users
            .retain(|_, user| now.saturating_sub(user.last_used) < idle);
    }

    pub(super) fn decide(&mut self, limits: &SendLimits, send: &BotSend<'_>, now: u64) -> Decision {
        let BotSend {
            hash,
            room,
            txn,
            bot,
            user,
            edit,
        } = *send;
        self.sweep(limits, now);
        let idle_ms = limits.idle_reset.as_millis() as u64;
        let bucket = self
            .buckets
            .entry((hash, room.to_owned()))
            .or_insert_with(|| Bucket {
                tokens: limits.burst as f64,
                last: now,
                txns: TxnRing::default(),
            });
        refill(bucket, limits, now);
        // SDK 重试的是数过的那条：上游按 txn 去重，网关也不再计数。
        if bucket.txns.has(txn) {
            return Decision::Pass;
        }
        // 跳数先判：被拒的那条不占频率的令牌，人说一句之后立刻能发。
        let run = self.rooms.entry(room.to_owned()).or_default();
        if now.saturating_sub(run.last_message) >= idle_ms {
            run.reset(now);
        }
        // 换了一个 Bot 说话才算一跳；同一个 Bot 接着说、任何 Bot 改自己的消息都不算。
        let turn = !edit && run.last_bot.as_deref().is_some_and(|last| last != bot);
        if turn && run.hop >= limits.hop_limit {
            let announce = !run.fired;
            run.fired = true;
            return Decision::HopLimited {
                announce,
                bot_user_ids: run.bots.iter().cloned().collect(),
            };
        }
        if bucket.tokens < 1.0 {
            let ms_per_token = 60_000.0 / limits.per_minute as f64;
            return Decision::RateLimited {
                retry_after_ms: ((1.0 - bucket.tokens) * ms_per_token).ceil() as u64,
            };
        }
        bucket.tokens -= 1.0;
        bucket.last = now;
        if turn {
            run.hop += 1;
        }
        if !edit {
            run.last_bot = Some(bot.to_owned());
        }
        run.last_message = now;
        if let Some(user) = user {
            run.bots.insert(user.to_owned());
        }
        bucket.txns.record(txn);
        Decision::Pass
    }
}

/// 按闲置的时间补回令牌，补满到桶容量。
fn refill(bucket: &mut Bucket, limits: &SendLimits, now: u64) {
    let elapsed = now.saturating_sub(bucket.last) as f64;
    let rate = limits.per_minute as f64 / 60_000.0;
    bucket.tokens = (bucket.tokens + elapsed * rate).min(limits.burst as f64);
    bucket.last = now;
}

/// 一条要判断的 Bot 发送。
#[derive(Clone, Copy)]
pub(super) struct BotSend<'a> {
    pub(super) hash: [u8; 32],
    pub(super) room: &'a str,
    pub(super) txn: &'a str,
    /// 认 Bot 用的键：用户 ID，认不出时是令牌哈希。
    pub(super) bot: &'a str,
    pub(super) user: Option<&'a str>,
    pub(super) edit: bool,
}
