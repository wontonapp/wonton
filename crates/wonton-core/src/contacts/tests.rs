//! 联系人的行为测试：同机的 Bot、对方家里的人、鉴权和重启。外部接口换成内存里的假货，断言联系人列表、
//! “等你确认”列表和对外的副作用（重建 Bot、推送、邀请）。跨机的在 `tests_remote`；
//! 各行为分在同名子模块，共用的假货和夹具留在这里。

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};

use futures_util::future::BoxFuture;
use wonton_protocol::{
    BotKeeper, BotRef, ContactApply, ContactError, ContactEvent, ContactKind, ContactRequest,
    ContactRequestPush, ContactState, PeerStatus,
};

use super::*;

/// 内存里的几台服务器：发出的事件先排队，测试调 [`Net::deliver_all`] 才送到，送的时候不持有发送方的锁。
#[derive(Default)]
pub(crate) struct Net {
    servers: Mutex<BTreeMap<String, Weak<Contacts>>>,
    queue: Mutex<Vec<(String, String, ContactEvent)>>,
    /// 配对状态，没写的已配对服务器按“已连上”。
    reach: Mutex<BTreeMap<String, PeerReach>>,
}

impl Net {
    pub(crate) async fn deliver_all(&self) {
        loop {
            let next = {
                let mut queue = self.queue.lock().unwrap();
                (!queue.is_empty()).then(|| queue.remove(0))
            };
            let Some((to, from, event)) = next else {
                return;
            };
            let target = self
                .servers
                .lock()
                .unwrap()
                .get(&to)
                .and_then(Weak::upgrade);
            if let Some(target) = target {
                target.receive(&from, event).await;
            }
        }
    }

    pub(crate) fn set_reach(&self, server: &str, reach: PeerReach) {
        self.reach.lock().unwrap().insert(server.to_owned(), reach);
    }

    pub(crate) fn queued(&self) -> Vec<ContactEvent> {
        self.queue
            .lock()
            .unwrap()
            .iter()
            .map(|(_, _, e)| e.clone())
            .collect()
    }
}

struct FakeLink {
    own: String,
    net: Arc<Net>,
    fail: Mutex<Option<ContactError>>,
}

impl PeerLink for FakeLink {
    fn reach(&self, server: &str) -> PeerReach {
        if let Some(reach) = self.net.reach.lock().unwrap().get(server) {
            return *reach;
        }
        if self.net.servers.lock().unwrap().contains_key(server) {
            PeerReach::Paired(PeerStatus::Connected)
        } else {
            PeerReach::NotPaired
        }
    }

    fn send(&self, server: &str, event: ContactEvent) -> BoxFuture<'_, Result<(), ContactFailure>> {
        let server = server.to_owned();
        Box::pin(async move {
            if let Some(kind) = *self.fail.lock().unwrap() {
                return Err(ContactFailure::new(kind, "测试让通道失败"));
            }
            self.net
                .queue
                .lock()
                .unwrap()
                .push((server, self.own.clone(), event));
            Ok(())
        })
    }
}

#[derive(Default)]
pub(crate) struct FakeDirectory {
    bots: Mutex<Vec<LocalBot>>,
}

impl Directory for FakeDirectory {
    fn bot(&self, bot: &BotRef) -> Result<Option<LocalBot>, String> {
        Ok(self
            .bots
            .lock()
            .unwrap()
            .iter()
            .find(|b| &b.bot == bot)
            .cloned())
    }

    fn bot_by_user(&self, user_id: &str) -> Result<Option<LocalBot>, String> {
        Ok(self
            .bots
            .lock()
            .unwrap()
            .iter()
            .find(|b| b.user_id == user_id)
            .cloned())
    }
}

#[derive(Default)]
pub(crate) struct FakeInvites {
    /// 下一次邀请的结果；空时发到，房间 ID 按人编。
    pub(crate) next: Mutex<Option<Result<InviteOutcome, ContactFailure>>>,
    pub(crate) states: Mutex<BTreeMap<String, InviteeState>>,
    pub(crate) sent: Mutex<Vec<String>>,
    pub(crate) withdrawn: Mutex<Vec<String>>,
    pub(crate) withdraw_fails: Mutex<bool>,
}

impl PersonInvites for FakeInvites {
    fn invite<'a>(
        &'a self,
        _bot: &'a LocalBot,
        user_id: &'a str,
    ) -> BoxFuture<'a, Result<InviteOutcome, ContactFailure>> {
        Box::pin(async move {
            self.sent.lock().unwrap().push(user_id.to_owned());
            self.next.lock().unwrap().take().unwrap_or_else(|| {
                Ok(InviteOutcome::Sent {
                    room_id: format!("!dm-{user_id}"),
                })
            })
        })
    }

    fn state<'a>(
        &'a self,
        _bot: &'a LocalBot,
        room_id: &'a str,
        _user_id: &'a str,
    ) -> BoxFuture<'a, Result<InviteeState, ContactFailure>> {
        Box::pin(async move {
            Ok(self
                .states
                .lock()
                .unwrap()
                .get(room_id)
                .copied()
                .unwrap_or(InviteeState::Invited))
        })
    }

    fn withdraw<'a>(
        &'a self,
        _bot: &'a LocalBot,
        room_id: &'a str,
        _user_id: &'a str,
    ) -> BoxFuture<'a, Result<(), ContactFailure>> {
        Box::pin(async move {
            if *self.withdraw_fails.lock().unwrap() {
                return Err(ContactFailure::new(ContactError::Upstream, "撤不回"));
            }
            self.withdrawn.lock().unwrap().push(room_id.to_owned());
            Ok(())
        })
    }
}
pub(crate) struct FakeEffects {
    receipts: Arc<ApplyReceipts>,
    pub(crate) rebuilt: Mutex<Vec<BotRef>>,
    /// 按 Bot 名给的下一次结果，取一次就没了；没给的按成功。
    pub(crate) next: Mutex<BTreeMap<String, ContactApply>>,
    /// 按 Bot 名让任务停住，直到测试放行：模拟一次慢慢的重建。
    holds: Mutex<BTreeMap<String, Hold>>,
    pub(crate) pushed: Mutex<Vec<(String, ContactRequestPush)>>,
}

pub(crate) struct Hold {
    reached: Arc<tokio::sync::Notify>,
    gate: Arc<tokio::sync::Notify>,
}

impl Hold {
    /// 等到任务停在这道门上。
    pub(crate) async fn reached(&self) {
        self.reached.notified().await;
    }

    pub(crate) fn release(&self) {
        self.gate.notify_one();
    }
}

impl FakeEffects {
    pub(crate) fn new(receipts: Arc<ApplyReceipts>) -> Self {
        Self {
            receipts,
            rebuilt: Mutex::default(),
            next: Mutex::default(),
            holds: Mutex::default(),
            pushed: Mutex::default(),
        }
    }

    pub(crate) fn fail(&self, bot: &str, apply: ContactApply) {
        self.next.lock().unwrap().insert(bot.to_owned(), apply);
    }

    /// 让这个 Bot 的下一次重建停在门上，返回门把手。
    pub(crate) fn hold(&self, bot: &str) -> Hold {
        let hold = Hold {
            reached: Arc::new(tokio::sync::Notify::new()),
            gate: Arc::new(tokio::sync::Notify::new()),
        };
        self.holds.lock().unwrap().insert(
            bot.to_owned(),
            Hold {
                reached: hold.reached.clone(),
                gate: hold.gate.clone(),
            },
        );
        hold
    }
}

impl Effects for FakeEffects {
    fn allowed_users_changed(&self, bot: &BotRef) -> tokio::sync::oneshot::Receiver<ContactApply> {
        self.rebuilt.lock().unwrap().push(bot.clone());
        let apply = self
            .next
            .lock()
            .unwrap()
            .remove(&bot.bot)
            .unwrap_or(ContactApply::Applied);
        let hold = self.holds.lock().unwrap().remove(&bot.bot);
        let receipts = self.receipts.clone();
        let bot = bot.clone();
        let (done, wait) = tokio::sync::oneshot::channel();
        tokio::spawn(async move {
            if let Some(hold) = hold {
                hold.reached.notify_one();
                hold.gate.notified().await;
            }
            receipts.record(&bot, apply.clone());
            let _ = done.send(apply);
        });
        wait
    }

    fn notify_request(&self, keeper: &str, push: ContactRequestPush) {
        self.pushed.lock().unwrap().push((keeper.to_owned(), push));
    }
}

/// 一台测试服务器。
pub(crate) struct Server {
    pub(crate) contacts: Arc<Contacts>,
    pub(crate) directory: Arc<FakeDirectory>,
    pub(crate) invites: Arc<FakeInvites>,
    pub(crate) effects: Arc<FakeEffects>,
    link: Arc<FakeLink>,
    pub(crate) dir: tempfile::TempDir,
    open_federation: bool,
}

impl Server {
    pub(crate) fn start(net: &Arc<Net>, name: &str) -> Self {
        Self::open(
            net,
            name,
            tempfile::tempdir().unwrap(),
            Arc::default(),
            false,
        )
    }

    /// 有名字模式（ADR-0051）：开放联邦，加“人”不要求对方配对。
    pub(crate) fn start_open(net: &Arc<Net>, name: &str) -> Self {
        Self::open(
            net,
            name,
            tempfile::tempdir().unwrap(),
            Arc::default(),
            true,
        )
    }

    fn open(
        net: &Arc<Net>,
        name: &str,
        dir: tempfile::TempDir,
        directory: Arc<FakeDirectory>,
        open_federation: bool,
    ) -> Self {
        let link = Arc::new(FakeLink {
            own: name.to_owned(),
            net: net.clone(),
            fail: Mutex::new(None),
        });
        let invites = Arc::new(FakeInvites::default());
        let receipts = Arc::new(ApplyReceipts::default());
        let effects = Arc::new(FakeEffects::new(receipts.clone()));
        let contacts = Contacts::open(
            dir.path().join("contacts.json"),
            name,
            Ports {
                directory: directory.clone(),
                link: link.clone(),
                invites: invites.clone(),
                effects: effects.clone(),
                receipts,
                open_federation,
            },
        )
        .unwrap();
        net.servers
            .lock()
            .unwrap()
            .insert(name.to_owned(), Arc::downgrade(&contacts));
        Self {
            contacts,
            directory,
            invites,
            effects,
            link,
            dir,
            open_federation,
        }
    }

    /// 核心重启：同一份记录重新读。
    pub(crate) fn restart(self, net: &Arc<Net>, name: &str) -> Self {
        Self::open(net, name, self.dir, self.directory, self.open_federation)
    }

    /// 加一个本机 Bot：私人 Bot 归 `keeper`；`keeper` 是 `owner` 时当共享 Bot。
    pub(crate) fn bot(&self, name: &str, keeper: &str) -> BotRef {
        let server = &self.contacts.own_server;
        let bot = BotRef {
            plugin_id: "ai.nous.hermes".into(),
            bot: name.into(),
        };
        let household = keeper == "owner";
        self.directory.bots.lock().unwrap().push(LocalBot {
            bot: bot.clone(),
            user_id: format!("@hermes-{name}:{server}"),
            display_name: Some(format!("Hermes {name}")),
            keeper: if household {
                BotKeeper::Household
            } else {
                BotKeeper::User {
                    username: keeper.into(),
                }
            },
            keeper_username: keeper.into(),
            keeper_display_name: (!household).then(|| keeper.to_uppercase()),
        });
        bot
    }

    pub(crate) fn fail_sends(&self, kind: Option<ContactError>) {
        *self.link.fail.lock().unwrap() = kind;
    }

    pub(crate) fn row(&self, bot: &BotRef, user: &str) -> Option<BotContact> {
        self.contacts
            .view(bot)
            .into_iter()
            .find(|c| c.user_id == user)
    }

    pub(crate) fn rebuilt(&self) -> Vec<String> {
        self.effects
            .rebuilt
            .lock()
            .unwrap()
            .iter()
            .map(|b| b.bot.clone())
            .collect()
    }
}

pub(crate) fn bot_request(user: &str) -> ContactRequest {
    ContactRequest {
        user_id: user.into(),
        kind: ContactKind::Bot,
    }
}

pub(crate) fn person_request(user: &str) -> ContactRequest {
    ContactRequest {
        user_id: user.into(),
        kind: ContactKind::Person,
    }
}

/// 以管它的人（Bot 名就是归属人的用户名，共享 Bot 归主人）发一条请求。
pub(crate) async fn ask(
    server: &Server,
    bot: &BotRef,
    request: ContactRequest,
) -> Result<Vec<BotContact>, ContactFailure> {
    let keeper = server.contacts.local_bot(bot)?.keeper_username;
    server.contacts.request(bot, &keeper, &request).await
}

pub(crate) fn state(server: &Server, bot: &BotRef, user: &str) -> Option<ContactState> {
    server.row(bot, user).map(|c| c.state)
}

mod bots;
mod declines;
mod listing;
mod people;
mod validation;
