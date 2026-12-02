//! 挪档：放在指定项前面的规则、不指定就落到那档末尾、找不到目标报错、跨档的落点。

use super::super::*;
use super::common::{entry, urls, view};

#[test]
fn move_puts_the_entry_before_the_given_one() {
    let mut view = view(vec![
        entry("https://first.example.org/", 0),
        entry("https://second.example.org/", 1),
        entry("https://third.example.org/", 1),
    ]);
    move_entry(
        &mut view,
        "https://third.example.org".into(),
        1,
        Some("https://second.example.org/".into()),
    )
    .unwrap();
    assert_eq!(
        urls(&view),
        [
            "https://first.example.org/",
            "https://third.example.org/",
            "https://second.example.org/"
        ]
    );
}

#[test]
fn move_without_a_before_goes_to_the_end_of_the_tier() {
    let mut view = view(vec![
        entry("https://first.example.org/", 0),
        entry("https://second.example.org/", 1),
        entry("https://third.example.org/", 2),
    ]);
    move_entry(&mut view, "https://first.example.org".into(), 1, None).unwrap();
    assert_eq!(
        urls(&view),
        [
            "https://second.example.org/",
            "https://first.example.org/",
            "https://third.example.org/"
        ]
    );
}

#[test]
fn move_rejects_a_missing_before() {
    let mut view = view(vec![entry("https://first.example.org/", 0)]);
    assert!(matches!(
        move_entry(
            &mut view,
            "https://first.example.org".into(),
            1,
            Some("https://gone.example.org/".into())
        ),
        Err(CoreError::InvalidInput { .. })
    ));
}

#[test]
fn move_before_itself_puts_it_at_the_front_of_the_tier() {
    let mut view = view(vec![
        entry("https://first.example.org/", 0),
        entry("https://second.example.org/", 1),
        entry("https://third.example.org/", 2),
    ]);
    move_entry(
        &mut view,
        "https://third.example.org".into(),
        1,
        Some("https://third.example.org/".into()),
    )
    .unwrap();
    assert_eq!(
        urls(&view),
        [
            "https://first.example.org/",
            "https://third.example.org/",
            "https://second.example.org/"
        ]
    );
}

#[test]
fn move_across_tiers_stays_before_a_before_in_a_higher_tier() {
    let mut view = view(vec![
        entry("https://first.example.org/", 0),
        entry("https://second.example.org/", 1),
        entry("https://third.example.org/", 2),
    ]);
    // third 挪进 0 档、放在 second 前面：second 在更高档，插在目标档的最后，排完仍排在它前面。
    move_entry(
        &mut view,
        "https://third.example.org".into(),
        0,
        Some("https://second.example.org/".into()),
    )
    .unwrap();
    assert_eq!(
        urls(&view),
        [
            "https://first.example.org/",
            "https://third.example.org/",
            "https://second.example.org/"
        ]
    );
}

#[test]
fn move_across_tiers_goes_to_the_front_of_the_tier_when_before_is_lower() {
    let mut view = view(vec![
        entry("https://first.example.org/", 0),
        entry("https://second.example.org/", 1),
        entry("https://third.example.org/", 1),
        entry("https://fourth.example.org/", 2),
    ]);
    // fourth 挪进 1 档、放在 first 前面：first 在更低档，按档位落在 1 档的开头。
    move_entry(
        &mut view,
        "https://fourth.example.org/".into(),
        1,
        Some("https://first.example.org/".into()),
    )
    .unwrap();
    assert_eq!(
        urls(&view),
        [
            "https://first.example.org/",
            "https://fourth.example.org/",
            "https://second.example.org/",
            "https://third.example.org/"
        ]
    );
}
