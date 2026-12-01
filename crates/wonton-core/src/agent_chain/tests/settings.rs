use wonton_protocol::ChainLimits;

pub use super::super::settings::AgentSettings;

/// 设置：没设过是默认值；改过的读回来还是改的，坏文件报错。
#[test]
fn agent_settings_default_and_round_trip() {
    use super::settings::AgentSettings;

    let dir = tempfile::tempdir().expect("临时目录");
    let path = dir.path().join("agent-settings.json");
    let settings = AgentSettings::open(&path).expect("打开设置");
    assert_eq!(settings.limits(), ChainLimits::default());

    let limits = ChainLimits {
        max_depth: 5,
        max_rounds: 9,
    };
    settings.set_limits(limits).expect("写上限");
    let reopened = AgentSettings::open(&path).expect("重开");
    assert_eq!(reopened.limits(), limits);

    std::fs::write(&path, "不是 JSON").unwrap();
    assert!(AgentSettings::open(&path).is_err());
}
