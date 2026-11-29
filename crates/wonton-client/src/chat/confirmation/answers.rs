use std::collections::HashMap;

use wonton_protocol::{Answer, ChatProblem, ConfirmationState};

/// 这台设备回答过的卡片，按卡片 ID。随 App 的进程结束：重启后核心已经把卡片移出等回答的列表，或者期限过了。
#[derive(Clone, Default)]
pub(crate) struct Answers {
    pub(super) answers: HashMap<String, AnswerProgress>,
    pub(super) stops: HashMap<String, StopProgress>,
}

#[derive(Clone)]
pub(in crate::chat) enum AnswerProgress {
    Sending(Answer, Option<String>),
    /// 结果来自核心的回复，列表可能还没更新。
    Settled(ConfirmationState),
    /// 核心不收这个回答，但不知道卡片现在是什么状态。
    Refused(ChatProblem),
    /// 没送到或者核心出错：可以再点。
    Failed(ChatProblem),
}

/// 主人点了卡片上放行时段的“停止”之后。
#[derive(Clone)]
pub(in crate::chat) enum StopProgress {
    Sending,
    Stopped,
    /// 核心说没有生效中的时段：已经结束了，比如到期或者核心重启过。
    AlreadyEnded,
    /// 没送到或者核心出错：可以再点。
    Failed(ChatProblem),
}

impl Answers {
    /// 开始回答 `id`。这张卡片在发或者答完了时返回假。
    pub(super) fn start(&mut self, id: &str, answer: Answer, choice_id: Option<String>) -> bool {
        if matches!(self.answers.get(id), None | Some(AnswerProgress::Failed(_))) {
            self.answers
                .insert(id.to_owned(), AnswerProgress::Sending(answer, choice_id));
            return true;
        }
        false
    }

    pub(super) fn finish(&mut self, id: String, outcome: AnswerProgress) {
        self.answers.insert(id, outcome);
    }

    /// 开始停止 `id` 打开的时段。在发或者已经停了时返回假。
    pub(super) fn start_stop(&mut self, id: &str) -> bool {
        if matches!(self.stops.get(id), None | Some(StopProgress::Failed(_))) {
            self.stops.insert(id.to_owned(), StopProgress::Sending);
            return true;
        }
        false
    }

    pub(super) fn finish_stop(&mut self, id: String, outcome: StopProgress) {
        self.stops.insert(id, outcome);
    }

    /// 这台设备在本进程里回答过这张卡片（答了什么、收没收下都算）。
    pub(in crate::chat) fn answered_here(&self, card_id: &str) -> bool {
        self.answers.contains_key(card_id)
    }
}
