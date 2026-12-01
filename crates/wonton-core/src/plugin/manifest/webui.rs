use super::super::{manifest_oidc, manifest_tabs};
use super::*;

pub(super) fn validate_webui(webui: &WebUi, runtime: Runtime) -> Result<(), ManifestError> {
    if let Some(problem) = manifest_tabs::validate_path("webui.path", &webui.path) {
        return Err(ManifestError::Invalid(problem));
    }
    if let Some(health) = &webui.health
        && let Some(problem) = manifest_tabs::validate_path("webui.health", health)
    {
        return Err(ManifestError::Invalid(problem));
    }
    // 静态网页的 webui 只有展示字段，服务端字段由 manifest_static 按“用不上”报。
    if runtime == Runtime::StaticWeb {
        return Ok(());
    }
    if webui.service.is_empty() {
        return Err(ManifestError::Invalid("webui.service 必填".to_owned()));
    }
    if webui.port == 0 {
        return Err(ManifestError::Invalid(
            "webui.port 必填，且不能为 0".to_owned(),
        ));
    }
    let invalid = |message: &str| Err(ManifestError::Invalid(message.to_owned()));
    if webui.oidc.is_some() && webui.sso != Sso::Oidc {
        return invalid("webui.oidc 只能和 sso: oidc 一起使用");
    }
    if webui.proxy.is_some() && webui.sso != Sso::Proxy {
        return invalid("webui.proxy 只能和 sso: proxy 一起使用");
    }
    match (webui.sso, &webui.oidc, &webui.proxy) {
        (Sso::Oidc, Some(client), _) => {
            if client.redirect_paths.is_empty()
                || client.redirect_paths.iter().any(|p| !p.starts_with('/'))
            {
                return invalid("webui.oidc.redirect_paths 至少一项，且每项以 / 开头");
            }
            if client.post_logout_paths.iter().any(|p| !p.starts_with('/')) {
                return invalid("webui.oidc.post_logout_paths 每项以 / 开头");
            }
            manifest_oidc::validate(client)?;
            Ok(())
        }
        (Sso::Oidc, None, _) => invalid("webui.sso 为 oidc 时必须提供 webui.oidc.redirect_paths"),
        (Sso::Proxy, _, Some(proxy)) if proxy.headers.is_empty() && proxy.cookies.is_empty() => {
            invalid("webui.proxy 至少声明一个请求头或 Cookie")
        }
        (Sso::Proxy, _, None) => invalid("webui.sso 为 proxy 时必须提供 webui.proxy"),
        _ => Ok(()),
    }
}
