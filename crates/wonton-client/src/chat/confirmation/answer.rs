use reqwest::header::CONTENT_TYPE;
use tokio::sync::watch;
use url::Url;
use wonton_l10n::l10n;
use wonton_protocol::{
    Answer, ChatFailure, ChatProblem, ConfirmationAnswer, ConfirmationReply, ConfirmationState,
    CoreError, ProxySettings, answer_path,
};

use super::super::login::ErrorBody;
use super::super::{ChatLink, invalid};
use super::errors::{answer_error, error_message, failure_reason};
use super::requests::tunnel_client;
use super::{ANSWER_TIMEOUT, AnswerProgress, Answers};
use crate::l10n::{CATALOG, language};

/// `POST <核心地址>/_wonton/confirmations/{id}`：请求走本地代理，核心凭隧道身份认出这台已配对设备。
pub(super) async fn send_answer(
    core_url: &Url,
    proxy: &ProxySettings,
    id: &str,
    answer: ConfirmationAnswer,
) -> AnswerProgress {
    let failed = |reason, message: String| {
        AnswerProgress::Failed(ChatProblem {
            reason,
            message: l10n!(
                CATALOG,
                language(),
                "chat-confirmation-answer-failed",
                message = message
            ),
        })
    };
    let url = match core_url.join(&answer_path(id)) {
        Ok(url) => url,
        Err(error) => return failed(ChatFailure::InvalidInput, error.to_string()),
    };
    let client = match tunnel_client(proxy, ANSWER_TIMEOUT) {
        Ok(client) => client,
        Err(error) => return failed(ChatFailure::Upstream, error.to_string()),
    };
    let body = serde_json::to_vec(&answer).expect("the answer always serializes to JSON");
    let response = client
        .post(url)
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await;
    // 请求可能已经到了核心，只是回应没回来。再点一次是安全的：核心只收一次，已经收下的会回“回答过了”。
    let lost = |error: reqwest::Error| {
        failed(
            ChatFailure::TransportUnavailable,
            l10n!(
                CATALOG,
                language(),
                "chat-confirmation-answer-lost",
                error = error.to_string()
            ),
        )
    };
    let response = match response {
        Ok(response) => response,
        Err(error) => return lost(error),
    };
    let status = response.status().as_u16();
    match response.bytes().await {
        Ok(body) => outcome(status, &body),
        Err(error) => lost(error),
    }
}

/// 按核心的回应区分结果。
fn outcome(status: u16, body: &[u8]) -> AnswerProgress {
    if (200..300).contains(&status) {
        return match serde_json::from_slice::<ConfirmationReply>(body) {
            Ok(reply) => AnswerProgress::Settled(reply.state),
            Err(error) => AnswerProgress::Failed(ChatProblem {
                reason: ChatFailure::Upstream,
                message: l10n!(
                    CATALOG,
                    language(),
                    "chat-confirmation-answer-failed",
                    message = l10n!(
                        CATALOG,
                        language(),
                        "chat-confirmation-response-unreadable",
                        error = error.to_string()
                    )
                ),
            }),
        };
    }
    let detail = serde_json::from_slice::<ErrorBody>(body)
        .ok()
        .map(|body| body.error);
    let kind = detail.as_ref().map(|detail| detail.kind.as_str());
    let message = error_message(status, body);
    match (status, kind) {
        // 核心说过期了：和卡片被标成过期是一回事。
        (409, Some("expired")) => AnswerProgress::Settled(ConfirmationState::Expired),
        // 回答过了（比如主人的另一台设备），或者核心已经没有这个确认（比如重启过）：再点也没用。
        (404 | 409, _) => AnswerProgress::Refused(ChatProblem {
            reason: ChatFailure::InvalidInput,
            message,
        }),
        _ => AnswerProgress::Failed(ChatProblem {
            reason: failure_reason(status),
            message: l10n!(
                CATALOG,
                language(),
                "chat-confirmation-answer-failed",
                message = message
            ),
        }),
    }
}

/// 占住的一张卡片和发这次回答要用的东西：发出去、按结果写回进展。
pub(super) struct PreparedAnswer {
    answers: watch::Sender<Answers>,
    core_url: Url,
    proxy: ProxySettings,
    id: String,
    body: ConfirmationAnswer,
}

impl PreparedAnswer {
    /// 发出回答并写回进展；只有核心明确确认收下回答才算成功。
    pub(super) async fn send(self) -> Result<(), CoreError> {
        let outcome = send_answer(&self.core_url, &self.proxy, &self.id, self.body).await;
        let refused = match &outcome {
            AnswerProgress::Settled(
                ConfirmationState::Running
                | ConfirmationState::Succeeded { .. }
                | ConfirmationState::Rejected,
            ) => None,
            AnswerProgress::Failed(problem) | AnswerProgress::Refused(problem) => {
                Some(problem.clone())
            }
            AnswerProgress::Settled(_) | AnswerProgress::Sending(..) => Some(ChatProblem {
                reason: ChatFailure::InvalidInput,
                message: l10n!(CATALOG, language(), "chat-unknown-answer"),
            }),
        };
        self.answers
            .send_modify(|answers| answers.finish(self.id, outcome));
        match refused {
            Some(problem) => Err(answer_error(&problem)),
            None => Ok(()),
        }
    }
}

impl ChatLink {
    /// 主人点了确认卡片上的按钮：经隧道发给核心，进展放进 `answers`。同一张卡片在发或者答完了就不再发：核心那边
    /// 也只收一次，这里是不让连点变成“回答过了”的报错。
    pub(super) fn answer_confirmation(
        &self,
        id: String,
        answer: Answer,
        choice_id: Option<String>,
        secrets: wonton_protocol::SecretValues,
        settings: wonton_protocol::SettingValues,
        devices: Vec<String>,
    ) -> Result<(), CoreError> {
        let answer = self.prepare_answer(id, answer, choice_id, secrets, settings, devices)?;
        let Some(answer) = answer else {
            return Ok(());
        };
        self.runtime.spawn(answer.send());
        Ok(())
    }

    /// 校验并占住这张卡片，返回一个发出去、写回进展的 future。已经答过、正在发时返回空。
    pub(super) fn prepare_answer(
        &self,
        id: String,
        answer: Answer,
        choice_id: Option<String>,
        secrets: wonton_protocol::SecretValues,
        settings: wonton_protocol::SettingValues,
        devices: Vec<String>,
    ) -> Result<Option<PreparedAnswer>, CoreError> {
        if answer == Answer::Unknown {
            return Err(invalid(&l10n!(CATALOG, language(), "chat-unknown-answer")));
        }
        let not_connected = || CoreError::NotReady {
            reason: l10n!(CATALOG, language(), "chat-action-not-connected"),
        };
        let proxy = self.home.view().proxy.ok_or_else(not_connected)?;
        let core_url = self.home.core_url().ok_or_else(not_connected)?;
        if !self
            .answers
            .send_if_modified(|answers| answers.start(&id, answer, choice_id.clone()))
        {
            return Ok(None);
        }
        Ok(Some(PreparedAnswer {
            answers: self.answers.clone(),
            core_url,
            proxy,
            id,
            body: ConfirmationAnswer {
                answer,
                choice_id,
                secrets,
                settings,
                devices,
            },
        }))
    }
}
