//! 上限按字符数算并报出字段；备注要题目显式开启才收。

use super::*;

/// 契约：题目和答案的上限按字符数算，超了报字段，不截断。
#[test]
fn limits_name_the_field() {
    let mut long = choice_item();
    let InboxPayload::Choice(payload) = &mut long.payload else {
        unreachable!()
    };
    payload.questions[0].question = "问".repeat(MAX_INBOX_QUESTION_CHARS + 1);
    let err = validate_item(&long).unwrap_err();
    assert_eq!(err.field(), "questions.question");

    let mut too_many = choice_item();
    let InboxPayload::Choice(payload) = &mut too_many.payload else {
        unreachable!()
    };
    payload.questions = (0..=MAX_INBOX_QUESTIONS)
        .map(|i| question(&format!("q{i}")))
        .collect();
    assert_eq!(
        validate_item(&too_many).unwrap_err().field(),
        "payload.questions"
    );

    let mut one_option = choice_item();
    let InboxPayload::Choice(payload) = &mut one_option.payload else {
        unreachable!()
    };
    payload.questions[0].options = vec![option("only", "唯一选项")];
    assert_eq!(
        validate_item(&one_option).unwrap_err().field(),
        "questions.options"
    );
}

/// 契约：备注默认不收；题目没开 note_enabled 时答案带 note 要报字段。
#[test]
fn notes_are_opt_in() {
    let mut item = choice_item();
    let InboxPayload::Choice(payload) = &mut item.payload else {
        unreachable!()
    };
    payload.questions[0].note_enabled = false;
    let input = |note: &str| InboxAnswerInput {
        answer_id: "a1".into(),
        action: InboxAnswerAction::Submit,
        answers: vec![InboxQuestionAnswer {
            question_id: "q0".into(),
            selected: vec!["nas".into()],
            note: Some(note.into()),
            ..Default::default()
        }],
        action_id: None,
        comment: None,
    };
    assert_eq!(
        validate_answer(&item, &input("用 2 号盘"))
            .unwrap_err()
            .field(),
        "answers.note"
    );
    let json = json!({
        "id": "q0", "header": "目标盘", "question": "备份到哪？",
        "options": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]
    });
    let question: InboxQuestion = serde_json::from_value(json).unwrap();
    assert!(
        !question.note_enabled,
        "旧数据缺 note_enabled 时默认不收备注"
    );
    let long = "备".repeat(MAX_INBOX_NOTE_CHARS + 1);
    let InboxPayload::Choice(payload) = &mut item.payload else {
        unreachable!()
    };
    payload.questions[0].note_enabled = true;
    assert_eq!(
        validate_answer(&item, &input(&long)).unwrap_err().field(),
        "answers.note"
    );
}
