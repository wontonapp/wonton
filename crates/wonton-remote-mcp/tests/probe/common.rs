//! 各行为子模块共用的探测截止时间预算。

use std::time::Duration;

// A 150 ms budget does not reliably cover a loopback handshake: with 13 tasks
// competing for one core the initialize request needed 0.23–0.46 s to reach the
// test server, and a loaded CI runner took over 0.44 s. The deadline then fires
// before the session is negotiated, so the cleanup DELETE asserted below never
// happens. The budget only has to outlive scheduling jitter; the timeout itself
// is still forced by the 60 s server delays and hanging bodies.
pub(super) const PROBE_BUDGET: Duration = Duration::from_secs(2);
// Latency bound for a whole deadline test: the budget, cleanup's own one-second
// cap, and one more second for scheduler jitter. Anything longer means the
// timeout is not enforced at all.
pub(super) const PROBE_LIMIT: Duration = Duration::from_secs(4);
