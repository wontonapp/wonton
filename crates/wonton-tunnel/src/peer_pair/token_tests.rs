use super::fixtures::{code, identity};
use super::*;

/// 令牌不进日志。
#[test]
fn debug_hides_the_token() {
    let code = code();
    let debug = format!("{code:?}");
    assert!(!debug.contains(code.token.expose()), "{debug}");
    let message = PeerMessage::Scan {
        token: code.token.clone(),
        identity: identity(),
    };
    assert!(!format!("{message:?}").contains(code.token.expose()));
}
