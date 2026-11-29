use super::revalidation_window;
use std::time::Duration;

#[test]
fn revalidation_balances_dead_relay_recovery_and_proven_slow_paths() {
    for (relay, slow, millis) in [
        (false, false, 1500),
        (true, false, 3000),
        (false, true, 8000),
        (true, true, 8000),
    ] {
        assert_eq!(
            revalidation_window(relay, slow),
            Duration::from_millis(millis)
        );
    }
}
