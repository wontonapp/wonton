use crate::inbox::InboxQuestion;

/// 把一道题的答案里的选项排成题干里的顺序（界面复现用；缺的不补）。
#[must_use]
pub fn ordered_selection(question: &InboxQuestion, selected: &[String]) -> Vec<String> {
    question
        .options
        .iter()
        .filter(|option| selected.iter().any(|id| id == &option.id))
        .map(|option| option.id.clone())
        .collect()
}
