use wonton_protocol::{
    AppLockViewModel, FamilyViewModel, FriendsState, FriendsViewModel, HomeStatus, MemberStatus,
    NotificationCategory, NotificationCategorySetting, PushMethod, PushStatus, RecoveryStatus,
    ServerName, SettingsEntry, SettingsSection, SettingsViewModel,
};

/// 好友页的人数、待处理请求数；还没取到列表时是 0。配对后入口一直可见。
pub(super) fn friends_count(view: &FriendsViewModel) -> Option<(u32, u32)> {
    let ready = view.state == FriendsState::Ready;
    Some((
        if ready {
            u32::try_from(view.friends.len()).unwrap_or(u32::MAX)
        } else {
            0
        },
        if ready {
            u32::try_from(view.incoming.len()).unwrap_or(u32::MAX)
        } else {
            0
        },
    ))
}

/// 成员入口的人数：还没移除的人数、待处理的加入请求数。要有“管理成员”才给这一项。
pub(super) fn members_summary(view: &FamilyViewModel) -> Option<(u32, u32)> {
    view.access.manages_members().then(|| {
        let count = view
            .members
            .members
            .iter()
            .filter(|member| member.status != MemberStatus::Removed)
            .count();
        (
            u32::try_from(count).unwrap_or(u32::MAX),
            u32::try_from(view.join_requests.requests.len()).unwrap_or(u32::MAX),
        )
    })
}

/// 常用的放前面：资料和服务器各占一组，然后是这台手机上的外观、语言、底栏和通知，再是聊天相关的，最后是很少点的。
/// 资料、服务器、默认 Agent 和引导都存在服务器上，没配对时不出现。
/// “其他服务器”只给主人：核心的配对接口只让主人设备读，列表取到过（`Some`）才说明这台设备是主人的，
/// 台数才拿得到。
#[allow(clippy::too_many_arguments)]
pub(super) fn settings_view(
    status: &HomeStatus,
    name: Option<ServerName>,
    recovery: RecoveryStatus,
    method: PushMethod,
    lock_screen: &crate::lock_screen::Hidden,
    push: &PushStatus,
    upgrade: bool,
    peers: Option<usize>,
    friends: Option<(u32, u32)>,
    members: Option<(u32, u32)>,
    app_lock: &AppLockViewModel,
) -> SettingsViewModel {
    let paired = !matches!(status, HomeStatus::NotConfigured);
    let backup = SettingsEntry::ChatBackup { recovery };
    let phone = vec![
        SettingsEntry::Appearance,
        SettingsEntry::Language,
        SettingsEntry::MyApps,
        SettingsEntry::Notifications {
            method,
            push: push.clone(),
            categories: NotificationCategory::ALL
                .into_iter()
                .map(|category| NotificationCategorySetting {
                    category,
                    lock_screen_private: lock_screen.hidden(category),
                })
                .collect(),
        },
        SettingsEntry::AppLock {
            enabled: app_lock.enabled,
            timeout: app_lock.timeout,
        },
    ];
    let groups = if paired {
        let mut groups = vec![
            vec![SettingsEntry::Profile],
            vec![SettingsEntry::Server {
                name,
                status: status.clone(),
                upgrade,
            }],
            phone,
            vec![backup],
            vec![SettingsEntry::RestartOnboarding, SettingsEntry::About],
        ];
        // 配对后入口一直可见；还没取到列表时按 0 显示（见 friends_count）。
        let (friends_count, requests) = friends.unwrap_or((0, 0));
        groups[0].push(SettingsEntry::Friends {
            count: friends_count,
            requests,
        });
        if let Some((count, requests)) = members {
            groups[0].push(SettingsEntry::Members { count, requests });
        }
        // 域名和服务器管理是一类；配对了就给，家里其他人的设备进去会看到“只有主人的设备能改”。
        groups[1].push(SettingsEntry::ClientsDomain);
        if let Some(peers_count) = peers {
            // “其他服务器”和服务器管理是一类：放在服务器的同一组里。
            groups[1].push(SettingsEntry::Peers {
                count: u32::try_from(peers_count).unwrap_or(u32::MAX),
            });
        }
        groups
    } else {
        vec![phone, vec![backup], vec![SettingsEntry::About]]
    };
    SettingsViewModel {
        sections: groups
            .into_iter()
            .map(|entries| SettingsSection { entries })
            .collect(),
    }
}
