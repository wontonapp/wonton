use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// 同时等管理员回答的请求条数上限。确认总线对一个调用方也只留 3 张，这里跟着它；公网谁都能交，
/// 不限会让管理员卡片被刷满。
const MAX_PENDING: usize = 3;
/// 结果留多久（卡片最多等十分钟，留够请求方回来看）。
const KEEP: Duration = Duration::from_secs(30 * 60);

/// 一条请求最后的结果。
#[derive(Clone)]
pub(super) enum Outcome {
    Approved,
    /// 等的时候对方的角色放开了，不用再记名单。
    Open,
    Denied,
    Expired,
    /// 对方被移除。
    Changed,
    /// 管理员卡片已经攒满（包括安装卡占掉的名额）。
    Busy,
    Unavailable(String),
}

pub(super) struct Entry {
    pub(super) target: String,
    pub(super) requester: String,
    pub(super) created: Instant,
    pub(super) outcome: Option<Outcome>,
}

/// 还在等或刚答完的请求，按 ID 存。
#[derive(Default)]
pub(crate) struct Requests {
    entries: Mutex<BTreeMap<String, Entry>>,
}

/// 登记一条待批；同一个人对同一个人只留一条。
pub(super) enum Reserve {
    Duplicate,
    TooMany,
}

impl Requests {
    pub(super) fn reserve(&self, target: &str, requester: &str) -> Result<String, Reserve> {
        let mut entries = self.entries.lock().expect("请求表的锁中毒");
        entries.retain(|_, entry| entry.created.elapsed() < KEEP);
        if entries.values().any(|entry| {
            entry.outcome.is_none() && entry.target == target && entry.requester == requester
        }) {
            return Err(Reserve::Duplicate);
        }
        if entries
            .values()
            .filter(|entry| entry.outcome.is_none())
            .count()
            >= MAX_PENDING
        {
            return Err(Reserve::TooMany);
        }
        let id = crate::secret::random_token();
        entries.insert(
            id.clone(),
            Entry {
                target: target.to_owned(),
                requester: requester.to_owned(),
                created: Instant::now(),
                outcome: None,
            },
        );
        Ok(id)
    }

    pub(super) fn finish(&self, id: &str, outcome: Outcome) {
        if let Some(entry) = self.entries.lock().expect("请求表的锁中毒").get_mut(id) {
            entry.outcome = Some(outcome);
        }
    }

    pub(super) fn get(&self, id: &str) -> Option<Entry> {
        let entries = self.entries.lock().expect("请求表的锁中毒");
        entries.get(id).map(|entry| Entry {
            target: entry.target.clone(),
            requester: entry.requester.clone(),
            created: entry.created,
            outcome: entry.outcome.clone(),
        })
    }
}
