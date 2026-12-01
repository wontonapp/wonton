use wonton_protocol::{AgentChainStatus, ChainLimits};

use super::super::Chains;
use super::common::{bot, harness, join, start};

/// 落盘后重开：链还在，进行中的转 `Ended`（重启断连），计数一致；停过的还是停过。
#[test]
fn reopening_keeps_chains_and_counts_and_ends_live_ones() {
    let h = harness();
    let (a, b) = (bot("app.a", "owner"), bot("app.b", "owner"));
    let running = start(&h, &a, "s-1", "@alex", "$e1").expect("开链").chain;
    join(&h, &running, &a, &b, "s-2", "$wake-b").expect("B 进链");
    let stopped = start(&h, &a, "s-3", "@alex", "$e2").expect("开链").chain;
    h.chains.stop(&stopped).expect("停链");

    let reopened = Chains::open(&h.path, ChainLimits::default()).expect("重开账本");
    let row = reopened.row(&running).expect("链还在");
    assert_eq!(row.status, AgentChainStatus::Ended);
    assert_eq!(row.rounds, 2);
    assert_eq!(row.bots.len(), 2);
    assert_eq!(
        reopened.row(&stopped).expect("停过的链还在").status,
        AgentChainStatus::Stopped
    );
    assert!(reopened.view().chains.is_empty(), "结束的不进列表");
    assert_eq!(reopened.session_chain("s-2"), None, "会话不落盘");
}
