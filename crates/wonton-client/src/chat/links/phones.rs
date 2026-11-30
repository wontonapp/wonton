use std::ops::Range;

/// 文字里的号码：`+` 紧跟国家码的 E.164 号码（至少 8 位），以及 `tel:` 明写出来的号码（短号也认）。
/// 允许空格、`-` 和括号分组。裸号码前面的字符是 ASCII 字母或数字时不算（`C+86…` 里的 `+` 太可能是算式）；
/// 紧跟在汉字后面算。
pub(crate) fn phones(text: &str) -> Vec<Range<usize>> {
    let mut phones = tel_numbers(text);
    let mut at = 0;
    while let Some(found) = text[at..].find('+') {
        let start = at + found;
        at = start + 1;
        if phones.iter().any(|phone| phone.contains(&start)) {
            continue;
        }
        let before = text[..start].chars().next_back();
        if before.is_some_and(|c| c.is_ascii_alphanumeric()) {
            continue;
        }
        let Some(end) = number_end(&text[start..]) else {
            continue;
        };
        if !(8..=15).contains(&digits(&text[start..start + end])) {
            continue;
        }
        phones.push(start..start + end);
        at = start + end;
    }
    phones.sort_by_key(|phone| phone.start);
    phones.dedup_by(|later, earlier| later.start < earlier.end);
    phones
}

const TEL: &str = "tel:";

/// `tel:` 后面跟的数字（前面允许空格）。整个片段都在返回的区间里，`rich` 照原样交给 `tel:` 的解析。
fn tel_numbers(text: &str) -> Vec<Range<usize>> {
    let mut numbers = Vec::new();
    for (start, _) in text.to_ascii_lowercase().match_indices(TEL) {
        if text[..start]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_ascii_alphanumeric())
        {
            continue;
        }
        let after = start + TEL.len();
        let rest = &text[after..];
        let lead = rest.len() - rest.trim_start_matches(' ').len();
        let Some(end) = number_end(&rest[lead..]) else {
            continue;
        };
        if (3..=15).contains(&digits(&rest[lead..lead + end])) {
            numbers.push(start..after + lead + end);
        }
    }
    numbers
}

/// 从 `+` 开始量到号码结束，去掉末尾的分隔符。返回的片段至少有一位数字。
fn number_end(text: &str) -> Option<usize> {
    let mut end = 0;
    for (at, c) in text.char_indices() {
        let ok = match c {
            '+' => at == 0,
            '0'..='9' => true,
            ' ' | '-' | '(' | ')' | '.' => true,
            _ => false,
        };
        if !ok {
            break;
        }
        if c.is_ascii_digit() {
            end = at + c.len_utf8();
        }
    }
    (end > 0).then_some(end)
}

pub(super) fn digits(text: &str) -> usize {
    text.bytes().filter(u8::is_ascii_digit).count()
}

/// `tel:` 里的号码：去掉分隔符，只留数字和开头的 `+`。
pub(super) fn canonical_phone(text: &str) -> Option<String> {
    let number: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '+')
        .collect();
    let plus = number.starts_with('+') || !number.contains('+');
    (plus && (2..=15).contains(&digits(&number))).then_some(number)
}
