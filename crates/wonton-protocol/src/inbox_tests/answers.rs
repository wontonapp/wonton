//! 答案要跟条目对得上，单选的“其他”可以直接答。

use super::*;

/// 契约：答案里的题目和选项必须对得上条目；单选题最多一项。
#[test]
fn answers_must_match_the_questions() {
    let input = |answers: Vec<InboxQuestionAnswer>| InboxAnswerInput {
        answer_id: "a1".into(),
        action: InboxAnswerAction::Submit,
        answers,
        action_id: None,
        comment: None,
    };
    let answer = |question_id: &str, selected: &[&str]| InboxQuestionAnswer {
        question_id: question_id.into(),
        selected: selected.iter().map(|s| (*s).to_owned()).collect(),
        ..Default::default()
    };
    validate_answer(&choice_item(), &input(vec![answer("q0", &["nas"])])).unwrap();
    assert!(validate_answer(&choice_item(), &input(vec![answer("q1", &["nas"])])).is_err());
    assert!(validate_answer(&choice_item(), &input(vec![answer("q0", &["nope"])])).is_err());
    assert!(validate_answer(&choice_item(), &input(vec![answer("q0", &[])]),).is_err());
    assert!(
        validate_answer(
            &choice_item(),
            &input(vec![answer("q0", &["nas", "local"])])
        )
        .is_err()
    );
    validate_answer(&choice_item(), &input(Vec::new())).unwrap_err();
}

/// 契约：单选的“其他”可以直接答，不选选项也行。
#[test]
fn other_is_an_answer() {
    let input = InboxAnswerInput {
        answer_id: "a1".into(),
        action: InboxAnswerAction::Submit,
        answers: vec![InboxQuestionAnswer {
            question_id: "q0".into(),
            other: Some("移动硬盘".into()),
            ..Default::default()
        }],
        action_id: None,
        comment: None,
    };
    validate_answer(&choice_item(), &input).unwrap();
}
