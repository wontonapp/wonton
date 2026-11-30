use std::sync::atomic::Ordering;

use wonton_l10n::Lang;
use wonton_protocol::{CoreError, PairingFailure, PairingStatus};

use super::super::HomeLink;
use super::state::Abandoned;
use super::text::{PairingText, failed};
use crate::l10n::language;

impl HomeLink {
    pub(crate) fn dismiss_pairing_failure(&self) -> Result<(), CoreError> {
        let mut state = self
            .pairing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let changed = self.view.send_if_modified(|view| {
            if matches!(view.pairing, Some(PairingStatus::Failed { .. })) {
                view.pairing = None;
                true
            } else {
                false
            }
        });
        if changed {
            state.text = None;
            state.language = None;
        }
        Ok(())
    }

    pub(super) fn set_pairing(&self, mut status: PairingStatus, text: PairingText) {
        let mut state = self
            .pairing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let lang = language();
        if let PairingStatus::Failed { message, .. } = &mut status {
            *message = text.render(lang);
        }
        state.text = Some(text);
        state.language = Some(lang);
        self.view.send_modify(|view| view.pairing = Some(status));
    }

    pub(in crate::home) fn refresh_pairing_language(&self) {
        let mut state = self
            .pairing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let lang = language();
        if state.language == Some(lang) {
            return;
        }
        let Some(text) = state.text.as_ref() else {
            return;
        };
        self.view.send_if_modified(|view| {
            let Some(PairingStatus::Failed { message, .. }) = &mut view.pairing else {
                return false;
            };
            let translated = text.render(lang);
            if *message == translated {
                false
            } else {
                *message = translated;
                true
            }
        });
        state.language = Some(lang);
    }

    /// 这一次配对的结果，后来又起的一次的不写。
    pub(super) fn finish_pairing(
        &self,
        attempt: u64,
        mut status: Option<PairingStatus>,
        text: Option<PairingText>,
        rendered_lang: Lang,
    ) {
        let mut state = self
            .pairing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let lang = language();
        if lang != rendered_lang
            && let (Some(PairingStatus::Failed { message, .. }), Some(text)) = (&mut status, &text)
        {
            *message = text.render(lang);
        }
        let changed = self.view.send_if_modified(|view| {
            let current = self.pair_attempt.load(Ordering::SeqCst) == attempt;
            if current {
                view.pairing = status;
            }
            current
        });
        if changed {
            state.progress = None;
            state.language = text.as_ref().map(|_| lang);
            state.text = text;
        }
    }

    /// 看门线程报的失败：只改还停在“正在配对”的这一次，已经有结果或者又起了一次的不盖掉。
    pub(super) fn abandon_pairing(&self, attempt: u64, abandoned: &Abandoned) {
        let text = match abandoned {
            Abandoned::Timeout(deadline) => PairingText::Timeout(*deadline),
            Abandoned::Ended => PairingText::Aborted,
        };
        let mut state = self
            .pairing_state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let lang = language();
        let changed = self.view.send_if_modified(|view| {
            let stuck = self.pair_attempt.load(Ordering::SeqCst) == attempt
                && matches!(view.pairing, Some(PairingStatus::InProgress { .. }));
            if stuck {
                view.pairing = Some(failed(
                    PairingFailure::TransportUnavailable,
                    text.render(lang),
                ));
            }
            stuck
        });
        if changed {
            state.progress = None;
            state.language = Some(lang);
            state.text = Some(text);
            tracing::warn!(?abandoned, "pairing ended without a result");
        }
    }
}
