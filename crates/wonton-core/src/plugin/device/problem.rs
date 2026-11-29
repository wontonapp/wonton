//! 选择不合格的原因、装不了的原因，以及它们按语言给出的文字。

use super::super::languages::Languages;
use crate::l10n::{list, text};

/// 选择不合格的原因。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectionProblem {
    /// 请求的格式或位置不在清单里。
    Unknown(String),
    /// 清单里的位置指向了不在的设备。
    Unavailable(String),
    /// 同一个位置选了两个，或者同一块盘勾了两次。
    Twice(String),
    /// 必需的位置没选。
    Missing(String),
    /// 硬盘只交给了第一个服务，却写了别的服务的 ID。
    NotADisk,
}

impl SelectionProblem {
    pub fn message(&self, langs: &Languages) -> String {
        match self {
            Self::Unknown(id) => text(langs, "plugin-install-device-unknown", &[("id", id.into())]),
            Self::Unavailable(id) => text(
                langs,
                "plugin-install-device-gone",
                &[("devices", id.into())],
            ),
            Self::Twice(id) => text(langs, "plugin-install-device-twice", &[("id", id.into())]),
            Self::Missing(service) => text(
                langs,
                "plugin-install-device-required",
                &[("service", service.into())],
            ),
            Self::NotADisk => text(langs, "plugin-install-device-not-a-disk", &[]),
        }
    }
}

/// 详情页按同一份已授权设备事实生成缺设备问题，关闭了的授权不泄漏到提示中。
pub fn problems(
    devices: &[wonton_protocol::PluginGrantedDevice],
    langs: &Languages,
) -> Vec<wonton_protocol::PluginProblem> {
    let gone: Vec<&str> = devices
        .iter()
        .filter(|device| !device.available)
        .map(|device| device.name.as_deref().unwrap_or(&device.path))
        .collect();
    if gone.is_empty() {
        return Vec::new();
    }
    vec![wonton_protocol::PluginProblem {
        reason: wonton_protocol::PluginFailure::DeviceUnavailable,
        message: format!(
            "{} {}",
            text(
                langs,
                "plugin-install-device-gone",
                &[("devices", list(langs, &gone).into())],
            ),
            text(langs, "plugin-install-device-gone-replug", &[]),
        ),
        min_version: None,
        settings: None,
    }]
}

pub(super) fn invalid_selection(message: String) -> super::super::manager::InstallError {
    super::super::manager::InstallError::Invalid(message)
}

pub(super) fn selection_error(
    problem: SelectionProblem,
    langs: &Languages,
) -> super::super::manager::InstallError {
    match problem {
        SelectionProblem::Unknown(_) | SelectionProblem::Twice(_) | SelectionProblem::NotADisk => {
            super::super::manager::InstallError::Invalid(problem.message(langs))
        }
        SelectionProblem::Missing(_) | SelectionProblem::Unavailable(_) => {
            super::super::manager::InstallError::DeviceUnavailable(problem.message(langs))
        }
    }
}
