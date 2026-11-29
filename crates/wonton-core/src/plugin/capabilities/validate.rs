use super::catalog::{EGRESS_PROXY, MODELS, has_no_consumer, lookup};
use super::naming::check_name;
use super::spec::{Capability, Credentials};
use crate::l10n::text;
use crate::plugin::languages::Languages;
use crate::plugin::manifest::{Manifest, ManifestError};
use crate::plugin::provides::Provides;

/// 这个插件是不是声明提供了这项能力。
pub fn is_provided(capability: &Capability, manifest: &Manifest) -> bool {
    let Some(provides) = &manifest.provides else {
        return false;
    };
    let (models, egress_proxy) = (MODELS.name, EGRESS_PROXY.name);
    match capability.name {
        x if x == models => provides.models.is_some(),
        x if x == egress_proxy => provides.egress_proxy.is_some(),
        _ => provides.capabilities.contains_key(capability.name),
    }
}

/// 清单是不是按名字提供了这个能力（含 `models`、`egress_proxy` 的专用字段）。
/// ADR-0061 第 9 节：提供方可以 `requires`/`wants` 自己也提供的能力。
pub fn is_self_provided(manifest: &Manifest, name: &str) -> bool {
    let Some(provides) = &manifest.provides else {
        return false;
    };
    provides.capabilities.contains_key(name)
        || (name == MODELS.name && provides.models.is_some())
        || (name == EGRESS_PROXY.name && provides.egress_proxy.is_some())
}

/// 清单的 `requires`/`wants` 和 `provides` 校验（ADR-0053）。
pub fn validate(manifest: &Manifest, langs: &Languages) -> Result<(), ManifestError> {
    for (field, names) in [("requires", &manifest.requires), ("wants", &manifest.wants)] {
        for name in names {
            check_name(name, langs)?;
            if has_no_consumer(name) {
                return Err(ManifestError::Invalid(text(
                    langs,
                    "plugin-capability-no-consumer",
                    &[("capability", name.as_str().into())],
                )));
            }
        }
        if let Some(duplicate) = first_duplicate(names) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-capability-duplicate",
                &[("field", field.into()), ("capability", duplicate.into())],
            )));
        }
    }
    if let Some(name) = manifest
        .requires
        .iter()
        .find(|name| manifest.wants.contains(name))
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-capability-in-both-lists",
            &[("capability", name.as_str().into())],
        )));
    }
    // `models` 只走 `wants`：网关不是安装门槛，提供方自己也提供时同样可以 wants。
    if manifest.requires.iter().any(|name| name == MODELS.name)
        && !is_self_provided(manifest, MODELS.name)
    {
        return Err(ManifestError::Invalid(text(
            langs,
            "plugin-capability-models-in-requires",
            &[],
        )));
    }
    // ADR-0061 第 9 节：提供方可以 requires 自己也提供的能力（按名字比，不写死某个能力），别的照旧拒。
    for name in &manifest.requires {
        if manifest.provides.is_some() && !is_self_provided(manifest, name) {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-capability-provider-requires",
                &[("capability", name.as_str().into())],
            )));
        }
    }
    if let Some(provides) = &manifest.provides {
        validate_provides(provides, langs)?;
    }
    Ok(())
}

fn validate_provides(provides: &Provides, langs: &Languages) -> Result<(), ManifestError> {
    for (name, service) in &provides.capabilities {
        check_name(name, langs)?;
        if service.port == 0 {
            return Err(ManifestError::Invalid(text(
                langs,
                "plugin-capability-port-zero",
                &[("capability", name.as_str().into())],
            )));
        }
        let hosted = lookup(name)
            .and_then(|capability| capability.hosted)
            .and_then(|hosted| hosted.mount);
        match (&service.mount, hosted) {
            (None, Some(_)) => {
                return Err(ManifestError::Invalid(format!(
                    "provides.{name}.mount 必填：托管能力要声明核心把目录挂到哪里"
                )));
            }
            (Some(_), None) => {
                return Err(ManifestError::Invalid(format!(
                    "provides.{name}.mount 只能写在要挂目录的托管能力上"
                )));
            }
            (Some(mount), Some(_)) => {
                crate::plugin::manifest_agent::validate_mount(
                    &format!("provides.{name}.mount"),
                    mount,
                )?;
            }
            (None, None) => {}
        }
        let required = matches!(
            lookup(name).map(|capability| capability.credentials),
            Some(Credentials::Required)
        );
        match (&service.credentials, required) {
            (None, true) => {
                return Err(ManifestError::Invalid(text(
                    langs,
                    "plugin-capability-credentials-required",
                    &[("capability", name.as_str().into())],
                )));
            }
            (Some(_), false)
                if lookup(name).is_some_and(|c| c.credentials == Credentials::None) =>
            {
                return Err(ManifestError::Invalid(text(
                    langs,
                    "plugin-capability-credentials-forbidden",
                    &[("capability", name.as_str().into())],
                )));
            }
            _ => {}
        }
        if name == wonton_protocol::media::MEDIA_CAPABILITY {
            for (field, empty) in [
                ("operations", service.operations.is_empty()),
                ("kinds", service.kinds.is_empty()),
            ] {
                if empty {
                    return Err(ManifestError::Invalid(text(
                        langs,
                        "plugin-capability-media-source-empty",
                        &[
                            ("capability", name.as_str().into()),
                            ("field", field.into()),
                        ],
                    )));
                }
            }
        }
        if let Some(credentials) = &service.credentials {
            for (field, argv) in [
                ("issue", &credentials.issue),
                ("revoke", &credentials.revoke),
            ] {
                if !argv
                    .iter()
                    .any(|arg| arg.contains(crate::plugin::provides::NAME_PLACEHOLDER))
                {
                    return Err(ManifestError::Invalid(text(
                        langs,
                        "plugin-capability-credentials-argv",
                        &[
                            ("capability", name.as_str().into()),
                            ("field", field.into()),
                            (
                                "placeholder",
                                crate::plugin::provides::NAME_PLACEHOLDER.into(),
                            ),
                        ],
                    )));
                }
            }
        }
    }
    Ok(())
}

fn first_duplicate(names: &[String]) -> Option<&str> {
    names.iter().enumerate().find_map(|(i, name)| {
        names[..i]
            .iter()
            .any(|prior| prior == name)
            .then_some(name.as_str())
    })
}
