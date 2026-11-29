use url::Url;
use wonton_l10n::l10n;
use wonton_protocol::{
    Answer, ChatFailure, ChatProblem, ConfirmationState, CoreError, ProxySettings,
};

use super::super::{ChatLink, invalid};
use super::errors::answer_error;
use super::requests::fetch_card;
use super::{ANSWER_TIMEOUT, AnswerProgress};
use crate::l10n::{CATALOG, language};

impl ChatLink {
    /// 通知动作等冷启动连接和回答结果，总计最多 30 秒。错误同时交回通知和卡片视图。
    pub(crate) async fn answer_from_push(
        &self,
        id: String,
        answer: Answer,
        choice_id: Option<String>,
    ) -> Result<(), CoreError> {
        let sending = matches!(
            self.answers.borrow().answers.get(&id),
            Some(AnswerProgress::Sending(..))
        );
        if sending {
            return Err(CoreError::NotReady {
                reason: l10n!(CATALOG, language(), "chat-action-not-connected"),
            });
        }
        let mut owns_answer = false;
        let result = tokio::time::timeout(ANSWER_TIMEOUT, async {
            let (core_url, proxy) = self.push_home().await?;
            let card = fetch_card(core_url, proxy, &id)
                .await
                .map_err(|problem| answer_error(&problem))?
                .ok_or_else(|| invalid(&l10n!(CATALOG, language(), "chat-unknown-answer")))?;
            if card.state != ConfirmationState::Pending
                || !card.secret_inputs.is_empty()
                || card.settings.is_some()
                || !card
                    .choices
                    .iter()
                    .any(|choice| choice.answer == answer && choice.choice_id == choice_id)
            {
                return Err(invalid(&l10n!(CATALOG, language(), "chat-unknown-answer")));
            }
            match self.prepare_answer(
                id.clone(),
                answer,
                choice_id,
                Default::default(),
                Default::default(),
                Default::default(),
            )? {
                Some(answer) => {
                    owns_answer = true;
                    answer.send().await
                }
                None => Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "chat-action-not-connected"),
                }),
            }
        })
        .await
        .unwrap_or_else(|_| {
            Err(CoreError::TransportUnavailable {
                reason: l10n!(CATALOG, language(), "chat-send-no-response"),
            })
        });
        if let Err(error) = &result {
            self.answers.send_modify(|answers| {
                // A second notification action must not overwrite the first request's progress.
                if !owns_answer
                    && matches!(answers.answers.get(&id), Some(AnswerProgress::Sending(..)))
                {
                    return;
                }
                answers.finish(
                    id,
                    AnswerProgress::Failed(ChatProblem {
                        reason: match error {
                            CoreError::InvalidInput { .. } => ChatFailure::InvalidInput,
                            CoreError::Unauthorized { .. } => ChatFailure::Unauthorized,
                            CoreError::TransportUnavailable { .. } => {
                                ChatFailure::TransportUnavailable
                            }
                            CoreError::NotReady { .. } => ChatFailure::NotReady,
                            _ => ChatFailure::Upstream,
                        },
                        message: error.to_string(),
                    }),
                );
            });
        }
        result
    }

    /// 外层通知动作持有总期限；这里等待隧道恢复，不把冷启动误判成永久未连接。
    pub(super) async fn push_home(&self) -> Result<(Url, ProxySettings), CoreError> {
        let mut home = self.home.subscribe();
        loop {
            let proxy = home.borrow_and_update().proxy.clone();
            if let Some(proxy) = proxy
                && let Some(url) = self.home.core_url()
            {
                return Ok((url, proxy));
            }
            if home.changed().await.is_err() {
                return Err(CoreError::NotReady {
                    reason: l10n!(CATALOG, language(), "chat-action-not-connected"),
                });
            }
        }
    }
}
