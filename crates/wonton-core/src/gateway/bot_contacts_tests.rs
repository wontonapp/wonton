//! 联系人接口的行为测试：设备门、谁能管哪个 Bot、错误类别的头和错误体，以及“等你确认”里的联系人请求。Bot 记录
//! 用插件管理器的真实记录（[`PluginDirectory`]），两台核心之间的通道和邀请用不出网的替身。
//!
//! 各行为分在同名子模块，共用的替身和带真实 Bot 记录的家庭留在 `common`。

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::BoxFuture;
use hyper::{Method, StatusCode};
use serde_json::{Value, json};
use wonton_protocol::{
    BotKeeper, BotRef, ContactApply, ContactApplyFailure, ContactEvent, ContactRequestPush,
    PeerStatus,
};

use super::fakes::loopback_tunnel_with;
use super::family_tests::send_as;
use super::tests::{CORE, TOKEN, owner};
use super::{Gateway, router};
use crate::config::PublicUrls;
use crate::contacts::wiring::PluginDirectory;
use crate::contacts::{
    ContactFailure, Contacts, Effects, InviteOutcome, InviteeState, LocalBot, PeerLink, PeerReach,
    PersonInvites, Ports,
};
use crate::http::HttpClient;
use crate::members::MemberRecord;
use crate::owner::OwnerStore;
use crate::plugin::PluginManager;
use crate::plugin::docker::Engine;
use crate::plugin::image_worker::ImageWorker;
use crate::plugin::lifecycle::LifecycleConfig;
use crate::plugin::manifest::PluginId;
use crate::plugin::store::Store;

pub(in crate::gateway) use common::*;

mod access;
mod apply;
mod common;
mod errors;
mod long_poll;
mod requests;

/// 家里两个人，各有一个私人 Bot。
pub(super) fn add_members(members: &crate::members::Members) {
    for username in ["alice", "bob"] {
        members
            .invite(MemberRecord {
                invited_by: None,
                username: username.to_owned(),
                user_id: format!("@{username}:test"),
                display_name: username.to_uppercase(),
                email: None,
                status: wonton_protocol::MemberStatus::Invited,
                role_id: "friend".to_owned(),
                wants_private_bot: true,
                private_bot: None,
                pairing_code_hash: None,
                pairing_code_expires_at_ms: None,
            })
            .unwrap();
    }
}
