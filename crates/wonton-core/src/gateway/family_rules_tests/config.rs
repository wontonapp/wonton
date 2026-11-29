//! 频率和跳数的配置项。

use super::*;

#[test]
fn the_bot_message_numbers_come_from_the_environment() {
    let configured = |pairs: &[(&str, &str)]| {
        let mut settings = vec![("WONTON_DATA_DIR".to_owned(), "/d".to_owned())];
        settings.extend(
            pairs
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string())),
        );
        Config::from_lookup(move |name| {
            settings
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        })
    };
    let limits = configured(&[
        ("WONTON_BOT_MSG_PER_MINUTE", "60"),
        ("WONTON_BOT_MSG_BURST", "30"),
        ("WONTON_BOT_MSG_HOP_LIMIT", "5"),
        ("WONTON_BOT_MSG_IDLE_RESET_SECS", "60"),
    ])
    .unwrap()
    .send_limits;
    assert_eq!(limits.per_minute, 60);
    assert_eq!(limits.burst, 30);
    assert_eq!(limits.hop_limit, 5);
    assert_eq!(limits.idle_reset, std::time::Duration::from_secs(60));
    // 默认值按 ADR-0045；0 没有意义：要么限要么不限，不设开关。
    assert_eq!(configured(&[]).unwrap().send_limits, SendLimits::default());
    for name in [
        "WONTON_BOT_MSG_PER_MINUTE",
        "WONTON_BOT_MSG_BURST",
        "WONTON_BOT_MSG_HOP_LIMIT",
    ] {
        let error = configured(&[(name, "0")]).unwrap_err().to_string();
        assert!(error.contains(name), "{name}：{error}");
    }
}
