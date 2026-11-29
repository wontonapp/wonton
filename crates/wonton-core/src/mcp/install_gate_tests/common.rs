//! 各行为子模块共用的角色、成员、卡片夹具和管理工具常量。

use super::*;

pub(in crate::mcp) const UNINSTALL: &str = "wonton__uninstall_plugin";
pub(in crate::mcp) const SET_PERMISSION: &str = "wonton__set_plugin_permission";
pub(in crate::mcp) const JOURNAL: &str = "app.example.journal";

pub(in crate::mcp) fn keeper(username: &str) -> Caller {
    Caller::for_bot(
        PluginId::parse("com.example.agent").unwrap(),
        None,
        username.to_owned(),
        BotKeeper::User {
            username: username.to_owned(),
        },
    )
}

pub(in crate::mcp) fn member(s: &Setup, username: &str, role: &str, status: MemberStatus) {
    let mut record = MemberRecord::for_test(username);
    record.role_id = role.to_owned();
    record.status = status;
    s.members.invite(record).unwrap();
    match status {
        MemberStatus::Joined => {
            s.members.mark_joined(username).unwrap();
        }
        MemberStatus::Removed => {
            s.members.remove(username, false, true).unwrap();
        }
        MemberStatus::Invited => {}
        MemberStatus::Other => panic!("unknown status cannot be created through the member API"),
    }
}

pub(in crate::mcp) fn role(s: &Setup, gate: Gate, manage_members: bool) -> String {
    s.bus
        .people
        .get()
        .unwrap()
        .roles
        .create(&RoleDraft {
            name: format!("{gate:?}-{manage_members}"),
            permissions: Permissions {
                install_apps: gate,
                manage_members,
                ..Permissions::strictest()
            },
        })
        .unwrap()
        .id
}

pub(in crate::mcp) async fn journal(s: &Setup) {
    let langs = Languages::from_header(Some("en"));
    let source = official_package(JOURNAL, "Journal", "");
    let package = PluginPackage::parse(&source, &langs).unwrap();
    s.manager
        .install_package(package, &[], langs)
        .await
        .unwrap();
}

pub(in crate::mcp) async fn card(bus: &Bus, recipient: Option<&str>) -> ConfirmationCard {
    let mut changed = bus.confirmations().subscribe();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            if let Some(card) = bus.confirmations().list(recipient).0.pop() {
                return card;
            }
            changed.changed().await.unwrap();
        }
    })
    .await
    .expect("confirmation was not created")
}

pub(in crate::mcp) fn has_journal(s: &Setup) -> bool {
    s.manager.is_installed(&PluginId::parse(JOURNAL).unwrap())
}

#[derive(Default)]
pub(in crate::mcp) struct AdminDevices {
    pub(in crate::mcp) recipients: Mutex<Vec<Option<String>>>,
    pub(in crate::mcp) delivered: tokio::sync::Notify,
}

impl Notifier for AdminDevices {
    fn post<'a>(
        &'a self,
        recipients: &'a super::super::Recipients,
        _card: &'a ConfirmationCard,
    ) -> BoxFuture<'a, Result<(), String>> {
        async move {
            let names: Vec<Option<String>> = match recipients {
                super::super::Recipients::Keeper(person) => vec![person.clone()],
                super::super::Recipients::Admins(admins) => std::iter::once(None)
                    .chain(admins.iter().cloned().map(Some))
                    .collect(),
            };
            for recipient in names {
                self.recipients.lock().unwrap().push(recipient);
                self.delivered.notify_one();
            }
            // 夹具里主人（None）名下没有设备，管理员都有：管理员名单空了就没人能答。
            match recipients {
                super::super::Recipients::Admins(admins) if !admins.is_empty() => Ok(()),
                _ => Err("no paired devices".into()),
            }
        }
        .boxed()
    }
}

pub(in crate::mcp) fn draft() -> Draft {
    Draft {
        title: "Install".into(),
        lines: Vec::new(),
        choices: [Answer::Approve, Answer::Reject]
            .into_iter()
            .map(|answer| CardChoice {
                answer,
                label: format!("{answer:?}"),
                choice_id: None,
            })
            .collect(),
        scope: None,
        plugin_id: Some(JOURNAL.into()),
        secret_inputs: Vec::new(),
        settings: None,
        category: None,
        permissions: Vec::new(),
        devices: Vec::new(),
    }
}
