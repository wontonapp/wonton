use tokio::runtime::Handle;
use tokio::sync::watch;
use wonton_protocol::{
    AppLockTimeout, AppLockViewModel, ChatViewModel, FamilyAccess, FamilyViewModel, FriendsState,
    FriendsViewModel, HomeStatus, HomeViewModel, JoinRequestRow, MemberRow, MemberStatus,
    NotificationCategory, NotificationCategorySetting, PeersState, PeersViewModel, Permissions,
    PluginsViewModel, PushMethod, PushStatus, RecoveryStatus, ServerName, ServersViewModel,
    SettingsEntry, SettingsViewModel,
};

use super::SettingsLink;
use super::view::{members_summary, settings_view};

fn no_lock() -> AppLockViewModel {
    AppLockViewModel::default()
}

fn entries(view: &SettingsViewModel) -> Vec<SettingsEntry> {
    view.sections
        .iter()
        .flat_map(|section| section.entries.clone())
        .collect()
}

#[test]
fn language_comes_right_after_appearance_before_and_after_pairing() {
    for status in [HomeStatus::NotConfigured, HomeStatus::Connected] {
        let view = settings_view(
            &status,
            None,
            RecoveryStatus::Unknown,
            PushMethod::Keepalive,
            &crate::lock_screen::Hidden::default(),
            &PushStatus::NoEndpoint,
            false,
            Some(0),
            None,
            None,
            &no_lock(),
        );
        let all = entries(&view);
        let appearance = all
            .iter()
            .position(|entry| entry == &SettingsEntry::Appearance)
            .expect("the settings home has an appearance entry");
        assert_eq!(all.get(appearance + 1), Some(&SettingsEntry::Language));
    }
}

#[test]
fn before_pairing_only_this_phones_settings_show() {
    let view = settings_view(
        &HomeStatus::NotConfigured,
        None,
        RecoveryStatus::Unknown,
        PushMethod::Keepalive,
        &crate::lock_screen::Hidden::default(),
        &PushStatus::NoEndpoint,
        false,
        None,
        None,
        None,
        &no_lock(),
    );
    assert_eq!(
        entries(&view),
        [
            SettingsEntry::Appearance,
            SettingsEntry::Language,
            SettingsEntry::MyApps,
            SettingsEntry::Notifications {
                method: PushMethod::Keepalive,
                push: PushStatus::NoEndpoint,
                categories: NotificationCategory::ALL
                    .into_iter()
                    .map(|category| NotificationCategorySetting {
                        category,
                        lock_screen_private: false
                    })
                    .collect(),
            },
            SettingsEntry::AppLock {
                enabled: false,
                timeout: AppLockTimeout::Immediate
            },
            SettingsEntry::ChatBackup {
                recovery: RecoveryStatus::Unknown
            },
            SettingsEntry::About,
        ]
    );
}

#[test]
fn after_pairing_profile_and_server_come_first() {
    let view = settings_view(
        &HomeStatus::Connected,
        Some(ServerName::Named {
            name: "办公室".into(),
        }),
        RecoveryStatus::Enabled,
        PushMethod::Keepalive,
        &crate::lock_screen::Hidden::default(),
        &PushStatus::Registered,
        true,
        None,
        None,
        None,
        &no_lock(),
    );
    assert_eq!(
        view.sections[0].entries,
        [
            SettingsEntry::Profile,
            SettingsEntry::Friends {
                count: 0,
                requests: 0
            }
        ]
    );
    assert_eq!(
        view.sections[1].entries,
        [
            SettingsEntry::Server {
                name: Some(ServerName::Named {
                    name: "办公室".into(),
                }),
                status: HomeStatus::Connected,
                upgrade: true
            },
            SettingsEntry::ClientsDomain,
        ]
    );
    assert!(entries(&view).contains(&SettingsEntry::RestartOnboarding));
}

/// 好友入口只在配对后出现，取到列表才带人数和待处理请求数。
#[test]
fn the_friends_entry_needs_pairing_and_a_loaded_list() {
    let view = |status: &HomeStatus, friends: Option<(u32, u32)>| {
        settings_view(
            status,
            None,
            RecoveryStatus::Unknown,
            PushMethod::Keepalive,
            &crate::lock_screen::Hidden::default(),
            &PushStatus::NoEndpoint,
            false,
            None,
            friends,
            None,
            &no_lock(),
        )
    };
    assert!(
        !entries(&view(&HomeStatus::NotConfigured, Some((3, 1)))).contains(
            &SettingsEntry::Friends {
                count: 3,
                requests: 1
            }
        )
    );
    assert!(
        entries(&view(&HomeStatus::Connected, None))
            .iter()
            .any(|entry| matches!(entry, SettingsEntry::Friends { .. }))
    );
    assert!(
        entries(&view(&HomeStatus::Connected, Some((3, 1)))).contains(&SettingsEntry::Friends {
            count: 3,
            requests: 1
        })
    );
}

/// 成员入口要有“管理成员”才有，人数不含已移除的，并带待处理的请求数。
#[test]
fn the_members_entry_needs_the_permission_and_counts_people() {
    let view = |access: FamilyAccess, members: u32, requests: u32| {
        let mut family = FamilyViewModel {
            access,
            ..FamilyViewModel::default()
        };
        family.members.members = (0..members)
            .map(|index| MemberRow {
                username: format!("m{index}"),
                user_id: format!("@m{index}:x"),
                display_name: String::new(),
                email: None,
                status: if index == 0 {
                    MemberStatus::Removed
                } else {
                    MemberStatus::Joined
                },
                role_id: "friend".into(),
                role_name: None,
                role_template: None,
                private_bot: None,
                code: None,
            })
            .collect();
        family.join_requests.requests = (0..requests)
            .map(|index| JoinRequestRow {
                id: format!("r{index}"),
                username: format!("r{index}"),
                display_name: String::new(),
                role_id: "friend".into(),
                role_name: None,
                role_template: None,
                device_name: String::new(),
                requested_at_ms: 0,
            })
            .collect();
        members_summary(&family)
    };
    let member = |manage: bool| FamilyAccess {
        permissions: Some(Permissions {
            manage_members: manage,
            ..Permissions::strictest()
        }),
        ..FamilyAccess::default()
    };
    assert_eq!(view(member(false), 2, 1), None);
    assert_eq!(view(member(true), 3, 2), Some((2, 2)));
}

/// “其他服务器”跟着配对列表走：列表取到过（这台设备是主人的）才给，台数是已配对的数量。
#[test]
fn the_peers_entry_follows_the_peers_list() {
    let view = |peers: Option<usize>| {
        settings_view(
            &HomeStatus::Connected,
            None,
            RecoveryStatus::Unknown,
            PushMethod::Keepalive,
            &crate::lock_screen::Hidden::default(),
            &PushStatus::NoEndpoint,
            false,
            peers,
            None,
            None,
            &no_lock(),
        )
    };
    let server_group = |view: &SettingsViewModel| view.sections[1].entries.clone();
    assert_eq!(
        server_group(&view(None)),
        [
            SettingsEntry::Server {
                name: None,
                status: HomeStatus::Connected,
                upgrade: false
            },
            SettingsEntry::ClientsDomain,
        ]
    );
    assert_eq!(
        server_group(&view(Some(2))),
        [
            SettingsEntry::Server {
                name: None,
                status: HomeStatus::Connected,
                upgrade: false
            },
            SettingsEntry::ClientsDomain,
            SettingsEntry::Peers { count: 2 },
        ]
    );
}

/// App 锁的开关和档位跟着核心的设置走。发送端都留着：`SettingsLink` 的等待循环在任一通道断开时收尾，
/// 一进来就断开会让它连第一次变化都不算。
#[tokio::test]
async fn the_app_lock_entry_follows_the_settings() {
    let (_app_lock_tx, app_lock_rx) = watch::channel(AppLockViewModel::default());
    let (_home, home_rx) = watch::channel(HomeViewModel {
        device_id: "device".into(),
        server_id: Some("server".into()),
        status: HomeStatus::Connected,
        path: None,
        current_relay: None,
        relays: Default::default(),
        notice: None,
        details: Default::default(),
        proxy: None,
        web_url: None,
        pairing: None,
        invite: None,
        keep_connection: false,
        just_recovered: false,
    });
    let (_chat, chat_rx) = watch::channel(chat_view_model());
    let (_plugins, plugins_rx) = watch::channel(PluginsViewModel::default());
    let (_peers, peers_rx) = watch::channel(peers_view_model());
    let (_friends, friends_rx) = watch::channel(friends_view_model());
    let (_family, family_rx) = watch::channel(FamilyViewModel::default());
    let (_servers, servers_rx) = watch::channel(ServersViewModel::default());
    let (_method, method_rx) = watch::channel(PushMethod::default());
    let (_lock_screen_tx, lock_screen_rx) = watch::channel(crate::lock_screen::Hidden::default());
    let link = SettingsLink::new(
        &Handle::current(),
        home_rx,
        chat_rx,
        plugins_rx,
        peers_rx,
        friends_rx,
        family_rx,
        servers_rx,
        method_rx,
        app_lock_rx,
        lock_screen_rx,
        None,
    );
    assert!(entries(&link.view()).contains(&SettingsEntry::AppLock {
        enabled: false,
        timeout: AppLockTimeout::Immediate
    }));
    let mut updates = link.sender().subscribe();
    _app_lock_tx.send_replace(AppLockViewModel {
        enabled: true,
        timeout: AppLockTimeout::FiveMinutes,
        ..Default::default()
    });
    updates.changed().await.unwrap();
    assert!(entries(&link.view()).contains(&SettingsEntry::AppLock {
        enabled: true,
        timeout: AppLockTimeout::FiveMinutes
    }));
}

#[tokio::test]
#[allow(clippy::too_many_lines)] // 一次把连接推送和升级标记的几种取值都走一遍，拆开只剩接线。
async fn follows_the_connection_push_and_core_upgrades() {
    let home = |status| HomeViewModel {
        device_id: "device".into(),
        server_id: Some("server".into()),
        status,
        path: None,
        current_relay: None,
        relays: Default::default(),
        notice: None,
        details: Default::default(),
        proxy: None,
        web_url: None,
        pairing: None,
        invite: None,
        keep_connection: false,
        just_recovered: false,
    };
    let (home_tx, home_rx) = watch::channel(home(HomeStatus::NotConfigured));
    let (chat_tx, chat_rx) = watch::channel(chat_view_model());
    let (plugins_tx, plugins_rx) = watch::channel(PluginsViewModel::default());
    let (peers_tx, peers_rx) = watch::channel(peers_view_model());
    let (_friends_tx, friends_rx) = watch::channel(friends_view_model());
    let (_family_tx, family_rx) = watch::channel(FamilyViewModel::default());
    let (_servers_tx, servers_rx) = watch::channel(ServersViewModel::default());
    let (_method_tx, method_rx) = watch::channel(PushMethod::default());
    let (_app_lock_tx, app_lock_rx) = watch::channel(AppLockViewModel::default());
    let (_lock_screen_tx, lock_screen_rx) = watch::channel(crate::lock_screen::Hidden::default());
    let link = SettingsLink::new(
        &Handle::current(),
        home_rx,
        chat_rx,
        plugins_rx,
        peers_rx,
        friends_rx,
        family_rx,
        servers_rx,
        method_rx,
        app_lock_rx,
        lock_screen_rx,
        None,
    );
    let mut updates = link.sender().subscribe();
    assert!(!entries(&link.view()).contains(&SettingsEntry::Profile));

    home_tx.send_replace(home(HomeStatus::Connected));
    updates.changed().await.unwrap();
    assert!(entries(&link.view()).contains(&SettingsEntry::Profile));

    chat_tx.send_modify(|chat| chat.push = PushStatus::Registered);
    updates.changed().await.unwrap();
    assert!(entries(&link.view()).iter().any(|entry| matches!(
        entry,
        SettingsEntry::Notifications {
            push: PushStatus::Registered,
            ..
        }
    )));

    // 跳过的版本不提示，和升级页的“跳过”一致。
    plugins_tx.send_modify(|plugins| {
        plugins.core_upgrade.offer = Some(wonton_protocol::CoreUpgradeOffer {
            digest: "sha256:new".into(),
            version: Some("0.2.0".into()),
            migrates: Vec::new(),
            compat: wonton_protocol::CoreUpgradeCompat::Unavailable,
        });
    });
    updates.changed().await.unwrap();
    let server = |link: &SettingsLink| link.view().sections[1].entries[0].clone();
    assert_eq!(
        server(&link),
        SettingsEntry::Server {
            name: None,
            status: HomeStatus::Connected,
            upgrade: true
        }
    );
    plugins_tx.send_modify(|plugins| plugins.core_upgrade.offer_skipped = true);
    updates.changed().await.unwrap();
    assert_eq!(
        server(&link),
        SettingsEntry::Server {
            name: None,
            status: HomeStatus::Connected,
            upgrade: false
        }
    );

    // 配对列表取到了，“其他服务器”这一行才出现，台数是已配对的数量。
    peers_tx.send_modify(|peers| {
        peers.state = PeersState::Ready;
        peers.peers = vec![wonton_protocol::PeerRow {
            server_name: "abc12345.wonton".into(),
            owner_user_id: "@alex:def67890.wonton".into(),
            owner_display_name: "Alex".into(),
            status: wonton_protocol::PeerStatus::Connected,
            last_connected_ms: None,
            detail: None,
        }];
    });
    updates.changed().await.unwrap();
    assert_eq!(
        link.view().sections[1].entries[1],
        SettingsEntry::ClientsDomain
    );
    assert_eq!(
        link.view().sections[1].entries[2],
        SettingsEntry::Peers { count: 1 }
    );
}

/// 还没取到列表时的配对状态；用例里会改它。
fn peers_view_model() -> PeersViewModel {
    PeersViewModel {
        state: PeersState::Loading,
        peers: Vec::new(),
        requests: Vec::new(),
        rejected: Vec::new(),
        code: None,
    }
}

fn friends_view_model() -> FriendsViewModel {
    FriendsViewModel {
        state: FriendsState::Loading,
        friends: Vec::new(),
        incoming: Vec::new(),
        outgoing: Vec::new(),
        blocked: Vec::new(),
        can_block_federation: false,
        public_access_off: false,
        my_link: None,
    }
}

/// 引导前后都不会变的一份聊天状态。
fn chat_view_model() -> ChatViewModel {
    ChatViewModel {
        ask: None,
        chat_layout_default: Default::default(),
        account: wonton_protocol::ChatAccount::SignedOut,
        sync: wonton_protocol::ChatSync::Idle,
        encryption: wonton_protocol::EncryptionStatus {
            verification: wonton_protocol::DeviceVerification::Unknown,
            recovery: RecoveryStatus::Unknown,
            recovery_key: None,
            backup_reminder: None,
            can_verify_with_other_device: false,
            can_reset: false,
            recovery_next_step: wonton_protocol::RecoveryNextStep::None,
            verification_flow: None,
            key_handoff: None,
        },
        installing_bots: Vec::new(),
        rooms: Vec::new(),
        shared_contacts: Vec::new(),
        problem: None,
        push: PushStatus::NoEndpoint,
        pending_confirmations: Vec::new(),
        settled_confirmations: Vec::new(),
        background_notifications: Vec::new(),
        bots: Vec::new(),
        own_private_bot: None,
        own_private_bot_problem: None,
    }
}
