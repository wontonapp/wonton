//! 配额月份按 UTC 自然月算。

#[test]
fn quota_month_uses_calendar_utc_not_fixed_thirty_day_windows() {
    assert_eq!(crate::metrics::utc_month(0), 1970 * 12);
    assert_eq!(crate::metrics::utc_month(2678399), 1970 * 12);
    assert_eq!(crate::metrics::utc_month(2678400), 1970 * 12 + 1);
}
