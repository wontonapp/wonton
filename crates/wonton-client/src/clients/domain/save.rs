use std::sync::Arc;

use wonton_protocol::{
    ClientsDomainState, ClientsFailure, ClientsProblem, CoreError, CredentialEntry,
    PutDomainRequest, SecretString,
};

use super::super::api;
use super::ClientsDomainLink;
use super::helpers::lock;
use super::view::apply;
use crate::l10n::text;

impl ClientsDomainLink {
    /// 校验通过才发 PUT；失败不动表单。
    pub(super) fn save(
        self: &Arc<Self>,
        suffix: Option<String>,
        provider: Option<String>,
        credentials: Vec<CredentialEntry>,
        other_credentials: String,
        accept_terms: bool,
    ) -> Result<(), CoreError> {
        if !accept_terms {
            return Err(invalid(text("clients-domain-terms", &[])));
        }
        let (editable, credentials_set, current_provider, other) = {
            let view = self.view.borrow();
            (
                view.suffix_editable,
                view.credentials_set,
                view.selected_provider.clone(),
                view.other_provider,
            )
        };
        let suffix = if editable {
            let suffix = normalize_suffix(&suffix.unwrap_or_default());
            if suffix.is_empty() {
                return Err(invalid(text("clients-domain-suffix", &[])));
            }
            match wonton_protocol::suffix_problem(&suffix) {
                None => {}
                Some(wonton_protocol::SuffixProblem::Invalid) => {
                    return Err(invalid(text("clients-domain-suffix-invalid", &[])));
                }
                Some(wonton_protocol::SuffixProblem::Ip) => {
                    return Err(invalid(text("clients-domain-suffix-ip", &[])));
                }
            }
            Some(suffix)
        } else {
            None
        };
        let (provider, credentials) = if other {
            let code = provider.unwrap_or_default().trim().to_owned();
            if code.is_empty() {
                return Err(invalid(text("clients-domain-provider", &[])));
            }
            (code, parse_other(&other_credentials)?)
        } else {
            let code = provider.or(current_provider).unwrap_or_default();
            if code.is_empty() {
                return Err(invalid(text("clients-domain-provider", &[])));
            }
            let changed = lock(&self.saved_provider).as_deref() != Some(code.as_str());
            if credentials.is_empty() && (!credentials_set || changed) {
                return Err(invalid(text("clients-domain-credentials", &[])));
            }
            (code, credentials)
        };
        let request = PutDomainRequest {
            suffix,
            provider,
            credentials,
            accept_terms,
        };
        self.view.send_modify(|view| {
            view.saving = true;
            view.problem = None;
        });
        self.put(request);
        Ok(())
    }

    /// 续期失败或过期后重试：沿用服务器上现在存的后缀、服务商和凭据，不动表单。
    pub(super) fn retry(self: &Arc<Self>) {
        let terms_accepted = self.view.borrow().terms_accepted;
        let provider = lock(&self.saved_provider)
            .clone()
            .filter(|provider| !provider.is_empty());
        let Some(provider) = provider else {
            self.view.send_modify(|view| {
                view.problem = Some(ClientsProblem {
                    kind: ClientsFailure::InvalidInput,
                    message: text("clients-domain-provider", &[]),
                });
            });
            return;
        };
        self.view.send_modify(|view| {
            view.saving = true;
            view.problem = None;
        });
        self.put(PutDomainRequest {
            suffix: None,
            provider,
            credentials: Vec::new(),
            accept_terms: terms_accepted,
        });
    }

    fn put(self: &Arc<Self>, request: PutDomainRequest) {
        let link = self.clone();
        self.spawn(async move {
            let outcome = match link.api() {
                Ok(api) => api.save(&request).await,
                Err(failure) => Err(failure),
            };
            match outcome {
                Ok(domain) => {
                    *lock(&link.saved_provider) = Some(request.provider);
                    link.view.send_modify(|view| {
                        view.saving = false;
                        view.problem = None;
                        view.state = ClientsDomainState::Ready;
                        apply(view, domain);
                    });
                }
                Err(failure) => link.fail_action(failure),
            }
        });
    }

    /// 保存/重试被拒：页面和表单还在，只提示这一条。
    fn fail_action(&self, failure: api::Failure) {
        tracing::debug!(
            kind = failure.problem.kind.as_str(),
            "clients domain operation failed"
        );
        self.view.send_modify(|view| {
            view.saving = false;
            view.problem = Some(failure.problem);
        });
    }
}

/// 域名去掉两边空白、末尾的点和大小写差异；其余校验交给 core。
fn normalize_suffix(raw: &str) -> String {
    raw.trim().trim_end_matches('.').to_ascii_lowercase()
}

/// “其他”的 `键=值` 原文：一行一项，键和值都去掉两边空白；写错的行报第几行。
fn parse_other(raw: &str) -> Result<Vec<CredentialEntry>, CoreError> {
    let mut entries = Vec::new();
    for (index, line) in raw.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let line_error = || {
            invalid(text(
                "clients-domain-other-line",
                &[("line", (index + 1).to_string().into())],
            ))
        };
        let (name, value) = line.split_once('=').ok_or_else(line_error)?;
        let name = name.trim();
        let value = value.trim();
        if name.is_empty() {
            return Err(line_error());
        }
        entries.push(CredentialEntry {
            name: name.to_owned(),
            value: SecretString::new(value),
        });
    }
    if entries.is_empty() {
        return Err(invalid(text("clients-domain-other-empty", &[])));
    }
    Ok(entries)
}

fn invalid(reason: String) -> CoreError {
    CoreError::InvalidInput { reason }
}
