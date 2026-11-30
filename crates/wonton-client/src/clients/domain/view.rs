use wonton_protocol::{
    CertificateState, ClientsDomainCertificate, ClientsDomainProvider, ClientsDomainState,
    ClientsDomainViewModel, DnsProviderPreset, DomainSettings,
};

use super::form::Selection;

/// 已存的服务商命中预设就选它，否则算“其他”；没存过时选排第一的预设（没有预设就选“其他”）。
pub(super) fn resolve(presets: &[DnsProviderPreset], stored: Option<&str>) -> Selection {
    if let Some(code) = stored {
        return if presets.iter().any(|preset| preset.code == code) {
            Selection::Preset(code.to_owned())
        } else {
            Selection::Other
        };
    }
    match presets.first() {
        Some(preset) => Selection::Preset(preset.code.clone()),
        None => Selection::Other,
    }
}

pub(super) fn build(
    domain: DomainSettings,
    presets: Vec<DnsProviderPreset>,
    selection: &Selection,
) -> ClientsDomainViewModel {
    let providers = presets
        .into_iter()
        .map(|preset| ClientsDomainProvider {
            code: Some(preset.code),
            name: preset.name,
            recommended: preset.recommended,
            signup_url: preset.signup_url,
            credential_vars: preset.credential_vars,
        })
        .chain(std::iter::once(ClientsDomainProvider {
            code: None,
            name: String::new(),
            recommended: false,
            signup_url: None,
            credential_vars: Vec::new(),
        }))
        .collect::<Vec<_>>();
    let (selected_provider, other_provider) = match selection {
        Selection::Preset(code) => (Some(code.clone()), false),
        Selection::Other => (None, true),
    };
    let credential_vars = match selection {
        Selection::Preset(code) => providers
            .iter()
            .find(|provider| provider.code.as_ref() == Some(code))
            .map(|provider| provider.credential_vars.clone())
            .unwrap_or_default(),
        Selection::Other => Vec::new(),
    };
    let desec = matches!(selection, Selection::Preset(code) if code == "desec");
    let mut view = ClientsDomainViewModel {
        state: ClientsDomainState::Ready,
        providers,
        selected_provider,
        other_provider,
        credential_vars,
        desec,
        saving: false,
        problem: None,
        ..ClientsDomainViewModel::default()
    };
    apply(&mut view, domain);
    view
}

/// 把服务器给的当前状态写进 ViewModel；选中的服务商由调用方维持。
pub(super) fn apply(view: &mut ClientsDomainViewModel, domain: DomainSettings) {
    let (certificate, retryable, details) = match domain.certificate {
        CertificateState::Renewing {
            not_after_ms,
            error,
        } => (
            CertificateState::Renewing {
                not_after_ms,
                error: error.clone(),
            },
            true,
            Some(error),
        ),
        CertificateState::Expired {
            not_after_ms,
            error,
        } => (
            CertificateState::Expired {
                not_after_ms,
                error: error.clone(),
            },
            true,
            Some(error),
        ),
        other => (other, false, None),
    };
    let suffix = domain.suffix;
    view.suffix = suffix;
    view.suffix_editable = domain.suffix_editable;
    view.credentials_set = domain.credentials_set;
    view.terms_accepted = domain.terms_accepted;
    view.certificate = ClientsDomainCertificate {
        state: certificate,
        retryable,
        details,
    };
    view.caa = domain.caa;
    view.caa_record = domain.caa_record;
    view.lan_record = domain.lan_record;
    view.lan_target = domain.lan_target;
    view.lan_record_name = view.suffix.as_ref().map(|suffix| format!("*.lan.{suffix}"));
}
