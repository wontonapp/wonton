//! 本机那份表上的编辑：加、改、删、挪档、n0 兜底，以及只读检查。

use std::cmp::Ordering;

use wonton_protocol::{
    CoreError, RelaySettingEntry, RelaySettingsView, RelaySource, RelayState, SecretString,
};

use super::{invalid, not_ready, token_value, validate_url};

pub(crate) fn add(
    view: &mut RelaySettingsView,
    url: String,
    token: Option<SecretString>,
    quic_port: Option<u16>,
    tier: Option<u8>,
) -> Result<(), CoreError> {
    editable(view)?;
    let (url, fragment_port) = validate_url(&url)?;
    if view.entries.iter().any(|entry| entry.url == url) {
        return Err(invalid("relays-duplicate", url));
    }
    let tier = tier.unwrap_or_else(|| {
        view.entries
            .iter()
            .map(|entry| entry.tier)
            .max()
            .unwrap_or(0)
    });
    view.entries.push(RelaySettingEntry {
        url,
        token: token_value(token),
        quic_port: quic_port.or(fragment_port),
        tier,
        source: RelaySource::Settings,
        state: RelayState::Unknown,
        editable: true,
    });
    view.entries.sort_by_key(|entry| entry.tier);
    Ok(())
}

/// 三个可选字段的空值含义同协议里的 [`wonton_protocol::RelaySettingsAction::Update`]：令牌空着不动、给空串清掉；
/// 端口空着清掉（地址里的 `#端口` 在参数空着时生效）；档位空着不动。
pub(crate) fn update(
    view: &mut RelaySettingsView,
    url: String,
    token: Option<SecretString>,
    quic_port: Option<u16>,
    tier: Option<u8>,
) -> Result<(), CoreError> {
    editable(view)?;
    let (url, fragment_port) = validate_url(&url)?;
    let entry = entry_mut(view, &url)?;
    if !entry.editable {
        return Err(not_ready("relays-locked"));
    }
    if let Some(token) = token {
        entry.token = token_value(Some(token));
    }
    entry.quic_port = quic_port.or(fragment_port);
    if let Some(tier) = tier {
        entry.tier = tier;
    }
    view.entries.sort_by_key(|entry| entry.tier);
    Ok(())
}

pub(crate) fn remove(view: &mut RelaySettingsView, url: String) -> Result<(), CoreError> {
    editable(view)?;
    let (url, _) = validate_url(&url)?;
    let index = position(view, &url)?;
    if !view.entries[index].editable {
        return Err(not_ready("relays-locked"));
    }
    view.entries.remove(index);
    Ok(())
}

/// 挪到 `tier` 档、放在 `before` 前面；`before` 为空时放这一档的最后。
///
/// 表按档位排序，插进排完序的表里的最终位置，插完不再被排走：`before` 和自己同档时插在它前面；
/// `before` 就是自己时放这一档的最前；`before` 在别的档时按档位算，在更高档就放目标档的最后
/// （仍排在它前面），在更低档就放目标档的开头。
pub(crate) fn move_entry(
    view: &mut RelaySettingsView,
    url: String,
    tier: u8,
    before: Option<String>,
) -> Result<(), CoreError> {
    editable(view)?;
    let (url, _) = validate_url(&url)?;
    let index = position(view, &url)?;
    if !view.entries[index].editable {
        return Err(not_ready("relays-locked"));
    }
    let before = before
        .map(|before| validate_url(&before).map(|(url, _)| url))
        .transpose()?;
    if let Some(before) = &before
        && before != &url
        && position(view, before).is_err()
    {
        return Err(invalid("relays-before-missing", before.clone()));
    }
    let mut entry = view.entries.remove(index);
    entry.tier = tier;
    let at = match &before {
        None => tier_end(view, tier),
        Some(before) if before == &url => tier_start(view, tier),
        Some(before) => {
            let at = position(view, before).expect("checked above");
            match view.entries[at].tier.cmp(&tier) {
                Ordering::Equal => at,
                Ordering::Greater => tier_end(view, tier),
                Ordering::Less => tier_start(view, tier),
            }
        }
    };
    view.entries.insert(at, entry);
    debug_assert!(view.entries.is_sorted_by_key(|entry| entry.tier));
    Ok(())
}

/// 排好序的表里，第一项落在 `tier` 或更高档的位置。
pub(crate) fn tier_start(view: &RelaySettingsView, tier: u8) -> usize {
    view.entries.partition_point(|entry| entry.tier < tier)
}

/// 排好序的表里，`tier` 这一档的结束位置（第一项更高档的位置）。
pub(crate) fn tier_end(view: &RelaySettingsView, tier: u8) -> usize {
    view.entries.partition_point(|entry| entry.tier <= tier)
}

pub(crate) fn set_n0(view: &mut RelaySettingsView, on: bool) -> Result<(), CoreError> {
    editable(view)?;
    view.n0 = on;
    Ok(())
}

/// 整张表由环境变量固定时，哪一步都改不了。
pub(crate) fn editable(view: &RelaySettingsView) -> Result<(), CoreError> {
    if view.locked_by_env {
        Err(not_ready("relays-locked"))
    } else {
        Ok(())
    }
}

pub(crate) fn position(view: &RelaySettingsView, url: &str) -> Result<usize, CoreError> {
    view.entries
        .iter()
        .position(|entry| entry.url == url)
        .ok_or_else(|| invalid("relays-missing", url))
}

pub(crate) fn entry_mut<'a>(
    view: &'a mut RelaySettingsView,
    url: &str,
) -> Result<&'a mut RelaySettingEntry, CoreError> {
    view.entries
        .iter_mut()
        .find(|entry| entry.url == url)
        .ok_or_else(|| invalid("relays-missing", url))
}
