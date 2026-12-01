//! 配对结果的投送：后续任务的类型和带重试的发送。

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use wonton_tunnel::peer_pair::{PeerIdentity, deliver_decision};

/// 配对结果重试送几次：对方暂时忙或刚好在重启时还能送到。
const DECISION_TRIES: u32 = 3;

/// 两次重试之间隔多久。
const DECISION_RETRY_PAUSE: Duration = Duration::from_secs(3);

/// 一次配对的后续任务。
pub(in crate::peers) type FollowUp = Pin<Box<dyn Future<Output = ()> + Send>>;

/// 配对结果重试送几次，送到就算。
pub(in crate::peers) async fn deliver_with_retries(
    endpoint: &iroh::Endpoint,
    addr: iroh::EndpointAddr,
    approved: bool,
    identity: PeerIdentity,
) -> bool {
    for attempt in 1..=DECISION_TRIES {
        match deliver_decision(endpoint, addr.clone(), approved, identity.clone()).await {
            Ok(()) => return true,
            Err(e) if attempt < DECISION_TRIES => {
                tracing::debug!(attempt, error = %e, "配对结果没有送到，稍后再试");
                tokio::time::sleep(DECISION_RETRY_PAUSE).await;
            }
            Err(e) => tracing::debug!(error = %e, "配对结果没有送到"),
        }
    }
    false
}
