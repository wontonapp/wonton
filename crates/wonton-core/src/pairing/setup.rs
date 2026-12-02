use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use crate::device::Devices;
use crate::friends::Friends;
use crate::members::Members;
use crate::roles::Roles;

use super::{CODE_TTL, OwnerLanguages, Pairing};

impl Pairing {
    pub fn new(
        devices: Arc<Devices>,
        members: Arc<Members>,
        owner_languages: OwnerLanguages,
    ) -> Self {
        Self::with_ttl(devices, members, owner_languages, CODE_TTL)
    }

    /// 测试用更短的有效期。
    pub fn with_ttl(
        devices: Arc<Devices>,
        members: Arc<Members>,
        owner_languages: OwnerLanguages,
        ttl: Duration,
    ) -> Self {
        Self {
            devices,
            members,
            owner_languages,
            roles: RwLock::new(None),
            friends: RwLock::new(None),
            ttl,
            codes: Mutex::new(HashMap::new()),
        }
    }

    pub fn devices(&self) -> &Devices {
        &self.devices
    }

    /// 接上配对时返回给被邀请人的实时角色记录。
    pub fn attach_roles(&self, roles: Arc<Roles>) {
        *self.roles.write().expect("配对角色锁中毒") = Some(roles);
    }

    pub(crate) fn attach_friends(&self, friends: Option<Arc<Friends>>) {
        *self.friends.write().expect("配对好友锁中毒") = friends;
    }
}
