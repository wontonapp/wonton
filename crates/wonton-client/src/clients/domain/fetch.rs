use std::sync::Arc;
use std::sync::atomic::Ordering;

use wonton_protocol::{ClientsDomainState, ClientsFailure};

use super::super::api;
use super::ClientsDomainLink;
use super::helpers::lock;
use super::view::{build, resolve};

impl ClientsDomainLink {
    pub(super) fn refresh(self: &Arc<Self>) {
        let link = self.clone();
        self.spawn(async move { link.fetch().await });
    }

    async fn fetch(self: Arc<Self>) {
        let _guard = self.queue.lock().await;
        // 刚配对完、隧道还在握手的几秒里打开页面，第一次取多半只拿到“连不上”。
        // 取设置是只读的，这里自己等一等，不让页面停在错误上要人点重试。
        let mut attempts = 0;
        let outcome = loop {
            let outcome = match self.api() {
                Ok(api) => {
                    // 隧道刚起来时请求会挂着不回：自己限时，别让页面永远停在“还在加载”。
                    let fetch = async {
                        let (providers, domain) = tokio::join!(api.providers(), api.domain());
                        match (providers, domain) {
                            (Ok(providers), Ok(domain)) => Ok((providers, domain)),
                            (Err(failure), _) | (_, Err(failure)) => Err(failure),
                        }
                    };
                    match tokio::time::timeout(std::time::Duration::from_secs(15), fetch).await {
                        Ok(outcome) => outcome,
                        Err(_) => Err(api::Failure::transport("timeout".into())),
                    }
                }
                Err(failure) => Err(failure),
            };
            match outcome {
                Err(failure)
                    if attempts < 8
                        && matches!(
                            failure.problem.kind,
                            ClientsFailure::Other
                                | ClientsFailure::CredentialsFailed
                                | ClientsFailure::PluginUnavailable
                        ) =>
                {
                    attempts += 1;
                    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                }
                outcome => break outcome,
            }
        };
        match outcome {
            Ok((presets, domain)) => {
                self.fetched.store(true, Ordering::SeqCst);
                let selection = resolve(&presets, domain.provider.as_deref());
                let served_suffix = domain.suffix.clone();
                // 第一次取（还没有服务端值）总是采用服务器的；之后表单脏了才保留。
                let dirty =
                    lock(&self.served).is_some() && !self.form_matches(&served_suffix, &selection);
                *lock(&self.saved_provider) = domain.provider.clone();
                *lock(&self.served) = Some((served_suffix, selection.clone()));
                let mut view = build(domain, presets, &selection);
                // 正在填的表单不被刷新冲掉；干净的表单换语言或换设备时整页跟着服务器走。
                if dirty {
                    let current = self.view.borrow();
                    view.suffix = current.suffix.clone();
                    view.selected_provider = current.selected_provider.clone();
                    view.other_provider = current.other_provider;
                    view.credential_vars = current.credential_vars.clone();
                    view.desec = current.desec;
                }
                self.view.send_modify(|current| *current = view);
            }
            Err(failure) => self.fail_load(failure),
        }
    }

    /// 首次取设置失败：整页进失败态，壳给一句话和重试（重试就是 `RefreshDomain`）。
    fn fail_load(&self, failure: api::Failure) {
        tracing::debug!(
            kind = failure.problem.kind.as_str(),
            "clients domain load failed"
        );
        let problem = failure.problem;
        self.view.send_modify(|view| {
            view.saving = false;
            view.problem = Some(problem.clone());
            view.state = ClientsDomainState::Failed { problem };
        });
    }
}
