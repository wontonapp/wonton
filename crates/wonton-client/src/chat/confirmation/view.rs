use std::time::{Duration, SystemTime, UNIX_EPOCH};

use wonton_protocol::{
    Answer, ConfirmationCard, ConfirmationState, ConfirmationView, ConfirmationWindow, WindowEnd,
    WindowView,
};

use super::errors::ended_note;
use super::{AnswerProgress, Answers, StopProgress};

/// 合成一张卡片现在该怎么显示：期限、这台设备的回答进展、放行时段。同一份输入算出同样的显示。
pub(crate) fn card_view(
    mut card: ConfirmationCard,
    answers: &Answers,
    now_ms: u64,
) -> ConfirmationView {
    let mut sending = None;
    let mut sending_choice_id = None;
    let mut problem = None;
    if card.state == ConfirmationState::Pending {
        if now_ms >= card.expires_at_ms {
            card.state = ConfirmationState::Expired;
        }
        match answers.answers.get(&card.id) {
            Some(AnswerProgress::Sending(answer, choice_id)) => {
                sending = Some(*answer);
                sending_choice_id.clone_from(choice_id);
            }
            Some(AnswerProgress::Settled(state)) => card.state = state.clone(),
            Some(AnswerProgress::Refused(refused)) => {
                card.choices.clear();
                problem = Some(refused.clone());
            }
            Some(AnswerProgress::Failed(failed)) => problem = Some(failed.clone()),
            None => {}
        }
    }
    if card.state == ConfirmationState::Pending {
        card.choices
            .retain(|choice| choice.answer != Answer::Unknown);
    } else {
        card.choices.clear();
        problem = None;
        sending = None;
        sending_choice_id = None;
    }
    let window = card
        .window
        .as_ref()
        .map(|window| window_view(&card.id, window, answers, now_ms));
    ConfirmationView {
        card,
        sending,
        sending_choice_id,
        problem,
        window,
    }
}

/// 时段以核心的列表为准。核心没来得及更新（比如停着）时，这里知道到期了，也知道自己停过。
fn window_view(
    id: &str,
    window: &ConfirmationWindow,
    answers: &Answers,
    now_ms: u64,
) -> WindowView {
    let stop = answers.stops.get(id);
    let mut window = window.clone();
    if window.ended.is_none() {
        window.ended = match stop {
            Some(StopProgress::Stopped) => Some(WindowEnd::Stopped),
            Some(StopProgress::AlreadyEnded) => Some(WindowEnd::Unknown),
            _ => (now_ms >= window.expires_at_ms).then_some(WindowEnd::Expired),
        };
    }
    match window.ended.map(|end| ended_note(end, window.allowed)) {
        Some(note) => WindowView::Ended { note },
        None => WindowView::Active {
            expires_at_ms: window.expires_at_ms,
            stopping: matches!(stop, Some(StopProgress::Sending)),
            problem: match stop {
                Some(StopProgress::Failed(problem)) => Some(problem.clone()),
                _ => None,
            },
        },
    }
}

/// 还有多久这张卡片要变显示：等回答的到期，或者生效中的时段到期。已经到期的是零，尽快刷新。
pub(in crate::chat) fn next_wakeup_of_card(
    card: &ConfirmationCard,
    now_ms: u64,
) -> Option<Duration> {
    let pending = (card.state == ConfirmationState::Pending).then_some(card.expires_at_ms);
    let window = card
        .window
        .as_ref()
        .filter(|window| window.ended.is_none())
        .map(|window| window.expires_at_ms);
    pending
        .into_iter()
        .chain(window)
        .filter(|expires_at_ms| *expires_at_ms > now_ms)
        .map(|expires_at_ms| expires_at_ms.saturating_sub(now_ms))
        .min()
        .map(Duration::from_millis)
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or_default()
}
