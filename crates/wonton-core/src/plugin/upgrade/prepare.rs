use super::super::lan::webui::{open_ports, switched};
use super::super::languages::Languages;
use super::super::manager::{InstallError, PluginManager};
use super::super::manifest::{Manifest, Permission, PluginId};
use super::super::package::PluginPackage;
use super::super::source_address::chosen_source;
use super::super::store::{EnabledPermission, InstalledRecord};
use super::check::installed_package;
use super::versions::{chosen_warnings, same_source};
use crate::l10n;
use wonton_protocol::{CardLine, InstallPreview};

/// 升到哪里。
pub enum UpgradeTo {
    /// 能升到的版本（官方索引、仓库最新的 tag 或第三方索引里的）。
    Offered,
    /// 主人选的来源。
    Source(String),
    /// 上传的插件包。
    Upload(Box<PluginPackage>),
}

/// 新版本让开关管着的局域网端口，旧版本没有开关时是开着的：开关算关，升级后关掉，主人可以在确认页上打开（ADR-0023）。
fn closing_ports(
    old: &PluginPackage,
    record: &InstalledRecord,
    new: &PluginPackage,
    langs: &Languages,
) -> Option<CardLine> {
    let switched_ports = switched(new).filter(|_| switched(old).is_none())?.ports;
    let open = open_ports(old, record.lan_webui);
    let closing: Vec<String> = switched_ports
        .iter()
        .filter(|p| open.contains(p))
        .map(|p| p.key())
        .collect();
    (!closing.is_empty()).then(|| CardLine {
        text: crate::l10n::text(
            langs,
            "plugin-settings-upgrade-lan-ports-closing",
            &[("ports", crate::l10n::list(langs, &closing).into())],
        ),
        emphasis: true,
    })
}

/// 升级确认页上要主人再看一遍的东西：新申请的权限和 widget 能力（标出新增的），以及风险提示。
struct Consent {
    permissions: Vec<wonton_protocol::PermissionLine>,
    widget_capability_lines: Vec<wonton_protocol::WidgetCapability>,
    notices: Vec<CardLine>,
}

/// 升级的可选项从哪来。
pub enum UpgradeSwitches {
    /// 请求带上的全集（App 按当前开关状态发）。
    Requested(Vec<EnabledPermission>),
    /// 沿用记录里的开关（Agent 的更新卡、静默更新）。执行时用升级读到的那份记录按 [`kept_enabled`] 算，
    /// 不在外面先算好传进来：主人在卡片挂着时、批准后做检查期间关掉的项都保持关着（#767）。
    Kept,
}

impl From<Vec<EnabledPermission>> for UpgradeSwitches {
    fn from(requested: Vec<EnabledPermission>) -> Self {
        Self::Requested(requested)
    }
}

/// 升级生效的可选项，确认卡的预览和执行都按它算，两边是同一个生效集。
pub(crate) fn switched_on(
    manifest: &Manifest,
    record: &InstalledRecord,
    old: &Manifest,
    switches: &UpgradeSwitches,
) -> Vec<EnabledPermission> {
    match switches {
        UpgradeSwitches::Requested(requested) => upgrade_enabled(manifest, record, old, requested),
        UpgradeSwitches::Kept => kept_enabled(manifest, record, old),
    }
}

/// 这一项在升级前就生效时的样子：以前开过的沿用原来的打开时间和人（ADR-0057）；旧版必需、新版改成可选的
/// 不是这次打开的，装的时候就授予了，时间记装的时候。按旧清单判断必需，不看记录的 `granted_permissions`：
/// 老 App 写下的记录里那里可能混着可选项。
fn carried(
    record: &InstalledRecord,
    old: &Manifest,
    permission: &Permission,
) -> Option<EnabledPermission> {
    record
        .enabled_permissions
        .iter()
        .find(|item| &item.permission == permission)
        .cloned()
        .or_else(|| {
            old.permissions
                .contains(permission)
                .then(|| EnabledPermission {
                    permission: permission.clone(),
                    since: record.installed_at,
                    opened_by: super::super::store::OpenedBy::Owner,
                })
        })
}

/// 请求带上的全集里，只有新版本还声明成可选的留下；升级前就生效的按 [`carried`] 沿用，其余是这次打开的。
fn upgrade_enabled(
    manifest: &Manifest,
    record: &InstalledRecord,
    old: &Manifest,
    requested: &[EnabledPermission],
) -> Vec<EnabledPermission> {
    requested
        .iter()
        .filter(|item| manifest.optional_permissions.contains_key(&item.permission))
        .map(|item| carried(record, old, &item.permission).unwrap_or_else(|| item.clone()))
        .collect()
}

/// 还没提交请求时的生效集：记录里开着、新版还是可选的项，加上旧版必需、新版改成可选的项。后者装着时一直
/// 生效，默认关掉就是升级悄悄收回了它；预览按开着画，App 照预览开关发出的请求就和装着的一样，要管理员批的
/// 人不会因为没动开关而被当成改权限（ADR-0057“可选保留：沿用开关”）。新版删掉或改成必需的项不留在这里：
/// 必需的由 `granted` 授予，留着会被当成打开了不可选的项，升级失败。
fn kept_enabled(
    manifest: &Manifest,
    record: &InstalledRecord,
    old: &Manifest,
) -> Vec<EnabledPermission> {
    let mut enabled: Vec<EnabledPermission> = record
        .enabled_permissions
        .iter()
        .filter(|item| manifest.optional_permissions.contains_key(&item.permission))
        .cloned()
        .collect();
    for permission in manifest.optional_permissions.keys() {
        if !enabled.iter().any(|item| &item.permission == permission)
            && let Some(item) = carried(record, old, permission)
        {
            enabled.push(item);
        }
    }
    enabled
}

/// 新版本比装着的版本多要的项。权限是装的时候就记下的 `granted_permissions` 对比，widget 能力是装着的清单对比：
/// 多出来的能力要主人再确认一次，App 见到 `added` 就照权限那样弹确认页。
fn consent_of(
    record: &InstalledRecord,
    package: &PluginPackage,
    old: &PluginPackage,
    enabled: &[EnabledPermission],
    langs: &Languages,
) -> Consent {
    let mut permissions =
        super::super::views_permissions::permission_lines(&package.manifest, enabled, langs);
    for line in &mut permissions {
        line.added = !record
            .granted_permissions
            .iter()
            .any(|granted| granted.to_string() == line.permission);
    }
    let added = super::super::manifest_widget::added(Some(&old.manifest), &package.manifest);
    let mut widget_capability_lines =
        super::super::manifest_widget::capabilities(&package.manifest);
    for line in &mut widget_capability_lines {
        line.added = added.contains(&line.capability);
    }
    let notices = super::super::manifest_widget::notices(
        widget_capability_lines
            .iter()
            .filter(|line| line.added)
            .map(|line| line.level),
        langs,
    );
    Consent {
        permissions,
        widget_capability_lines,
        notices,
    }
}

impl PluginManager {
    /// 请求带上的可选项全集（App 按当前开关状态发）先解析成记录条目，再和记录合成生效集；
    /// 还没提交请求的预览（详情页、Agent 卡）给 `None`，按 [`kept_enabled`] 算。
    fn requested_enabled(
        manifest: &Manifest,
        record: &InstalledRecord,
        old: &Manifest,
        requested: Option<&[String]>,
    ) -> Result<Vec<EnabledPermission>, InstallError> {
        let switches = match requested {
            None => UpgradeSwitches::Kept,
            Some(names) => UpgradeSwitches::Requested(
                super::super::store::parse_enabled(
                    names,
                    super::super::store::OpenedBy::Owner,
                    super::super::manager::now_secs(),
                )
                .map_err(|e| InstallError::Invalid(e.to_string()))?,
            ),
        };
        Ok(switched_on(manifest, record, old, &switches))
    }

    /// 升级预览：默认取能升到的版本，也可以是主人选的来源或者上传的插件包。什么也不改。
    /// `requested` 是升级请求带上的可选项全集（App 按当前开关状态发，同
    /// [`wonton_protocol::UpgradeRequest::enabled_permissions`]）：给了就按它算生效集，确认卡和执行看到的是同一份；
    /// 还没提交请求的预览（详情页、Agent 卡）给 `None`，按记录里开着的算。
    pub async fn preview_upgrade(
        &self,
        id: &PluginId,
        to: UpgradeTo,
        requested: Option<&[String]>,
        langs: &Languages,
    ) -> Result<InstallPreview, InstallError> {
        let _changing = self.dependencies.changing.lock().await;
        let record = self.upgradable_record(id, langs)?;
        let chosen = !matches!(to, UpgradeTo::Offered);
        let upload = matches!(to, UpgradeTo::Upload(_));
        let package = match to {
            UpgradeTo::Offered => self.latest_package(&record).await?,
            UpgradeTo::Source(source) => self.fetch_source(&chosen_source(&source, langs)?).await?,
            UpgradeTo::Upload(package) => *package,
        };
        if chosen {
            Self::check_same_plugin(&package, &record, langs)?;
            let installed = installed_package(&record, &self.owner_languages())?;
            // 内容一样但来源不同的要放行：装它的索引删了之后，主人靠这个改跟仓库走，不用等上游出新版本。
            if installed.digest() == package.digest() && same_source(&record, &package) {
                return Err(InstallError::Invalid(crate::l10n::text(
                    langs,
                    "plugin-settings-upgrade-same-version",
                    &[("version", record.version.as_str().into())],
                )));
            }
        }
        let old = installed_package(&record, langs)?;
        let enabled =
            Self::requested_enabled(&package.manifest, &record, &old.manifest, requested)?;
        let blocked = self.host_block(&package.manifest, langs).await?;
        let mut preview = self
            .preview_with(
                &package,
                langs,
                blocked,
                record.written_by.clone(),
                &enabled,
                Some(&record),
            )
            .await?;
        if let Some(reason) = self.upgrade_capability_block(&package, langs)? {
            preview.blocked = Some(reason);
            preview.blocked_category = Some(wonton_protocol::BlockedCategory::CapabilityDropped);
        }
        preview.upgrade_from = Some(record.version.clone());
        // 这个核的升级请求收 `connect_plugins`：升级页可以对想用它的应用给开关。
        preview.upgrade_connects = true;
        preview.secret_inputs = self.missing_secret_inputs(id, &package.manifest, langs);
        if upload {
            preview.source = Some(self.staged.stage(package.clone()));
        }
        let warnings = chosen_warnings(&record, &package, langs);
        preview.notices.splice(0..0, warnings);
        let consent = consent_of(&record, &package, &old, &enabled, langs);
        preview.permissions = consent.permissions;
        preview.widget_capabilities = consent.widget_capability_lines;
        preview.notices.extend(consent.notices);
        preview
            .notices
            .extend(closing_ports(&old, &record, &package, langs));
        // 以前可选、现在关着又改成必需：这个版本要主人重新确认一次。
        for permission in &package.manifest.permissions {
            let was_optional = old.manifest.optional_permissions.contains_key(permission);
            let was_enabled = record
                .enabled_permissions
                .iter()
                .any(|item| &item.permission == permission);
            if was_optional && !was_enabled {
                preview.notices.push(CardLine {
                    text: l10n::text(
                        langs,
                        "upgrade-optional-became-required",
                        &[("permission", permission.to_string().into())],
                    ),
                    emphasis: true,
                });
            }
        }
        // 以前可选、这个版本去掉了：关掉它的开关不再出现。
        for permission in old.manifest.optional_permissions.keys() {
            if !package
                .manifest
                .optional_permissions
                .contains_key(permission)
            {
                preview.notices.push(CardLine {
                    text: l10n::text(
                        langs,
                        "upgrade-optional-removed",
                        &[("permission", permission.to_string().into())],
                    ),
                    emphasis: false,
                });
            }
        }
        preview.lan_webui = switched(&package).map(|s| {
            let kept = record.lan_webui && switched(&old).is_some();
            s.offer(kept, langs)
        });
        preview.always_allowed = self.always_allowed(id, langs);
        Ok(preview)
    }

    /// 升级预览里要填的密钥：只列还没填的，已经填过的沿用。
    fn missing_secret_inputs(
        &self,
        id: &PluginId,
        manifest: &super::super::manifest::Manifest,
        langs: &Languages,
    ) -> Vec<wonton_protocol::SecretInput> {
        let filled = self
            .store
            .secrets()
            .load(id)
            .ok()
            .flatten()
            .unwrap_or_default();
        super::super::secret_input::lines(manifest, &|name| filled.contains_key(name), true, langs)
    }
}

/// 升级要用的设置值：旧值叠在请求上，再按新 Schema 校验。新版本删掉了设置时值一起丢掉。
pub(super) fn upgrade_values(
    package: &PluginPackage,
    record: &InstalledRecord,
    given: &wonton_protocol::SettingValues,
    langs: &Languages,
) -> Result<super::super::settings::Values, InstallError> {
    let update: std::collections::HashMap<_, _> = given
        .iter()
        .map(|(name, value)| (name.clone(), Some(value.clone())))
        .collect();
    match super::super::settings::load(package, langs)? {
        Some(schema) => {
            super::super::settings::value::merged(&schema, &record.settings, &update, langs)
                .map_err(|fields| super::super::settings::value_error(fields, langs))
        }
        None if given.is_empty() => Ok(super::super::settings::Values::new()),
        None => {
            let fields = given
                .keys()
                .map(|name| wonton_protocol::SettingsFieldError {
                    name: name.clone(),
                    kind: wonton_protocol::SettingsFieldProblemKind::UnknownField,
                    message: crate::l10n::text(langs, "plugin-settings-value-unknown-field", &[]),
                })
                .collect();
            Err(super::super::settings::value_error(fields, langs))
        }
    }
}
