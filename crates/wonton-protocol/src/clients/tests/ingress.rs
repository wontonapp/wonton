//! 自建中继的入口类型有自己的 tag，不被当成未知取值。

use super::*;

#[test]
fn our_relay_ingress_is_not_seen_as_other() {
    round_trip(json!("our_relay"), IngressKind::OurRelay);
    parses_as_other::<IngressKind>(json!("another"));
    round_trip(json!("other"), IngressKind::Other);
    let request = PutIngressRequest::OurRelay {};
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        json!({"kind": "our_relay"})
    );
    round_trip(json!({"kind": "our_relay"}), request);
}
