//! 大小和容量边界：应答体算到字节、缓存数到条、SRV 记录数正好卡在界上。

use super::*;

#[test]
fn response_limit_accepts_exact_threshold_and_rejects_one_extra_byte() {
    let mut body = Vec::new();
    append_bounded(&mut body, &vec![b'x'; MAX_RESPONSE_BYTES - 1]).unwrap();
    assert_eq!(body.len(), MAX_RESPONSE_BYTES - 1);
    append_bounded(&mut body, b"x").unwrap();
    assert_eq!(body.len(), MAX_RESPONSE_BYTES);
    assert!(append_bounded(&mut body, b"x").is_err());
    assert_eq!(body.len(), MAX_RESPONSE_BYTES);
}

#[test]
fn cache_expiry_and_capacity_have_exact_boundaries() {
    let cache = Cache::new();
    cache.insert("server".into(), 7, Duration::ZERO);
    assert_eq!(
        cache.get("server", DISCOVERY_TTL - Duration::from_nanos(1)),
        Some(7)
    );
    assert_eq!(cache.get("server", DISCOVERY_TTL), None);
    for n in 0..CACHE_CAPACITY {
        cache.insert(n.to_string(), n, Duration::from_secs(n as u64));
    }
    assert_eq!(cache.len(), CACHE_CAPACITY);
    cache.insert(
        "extra".into(),
        99,
        Duration::from_secs(CACHE_CAPACITY as u64),
    );
    assert_eq!(cache.len(), CACHE_CAPACITY);
    assert_eq!(
        cache.get("0", Duration::from_secs(CACHE_CAPACITY as u64)),
        None
    );
}

#[test]
fn srv_record_limit_is_exact() {
    let exact = vec![srv("target.example", 8448); MAX_SRV_RECORDS];
    assert_eq!(exact.len(), MAX_SRV_RECORDS);
    assert_eq!(dns::order_srv(exact).unwrap().len(), MAX_SRV_RECORDS);
    let excessive = vec![srv("target.example", 8448); MAX_SRV_RECORDS + 1];
    assert_eq!(excessive.len(), MAX_SRV_RECORDS + 1);
    assert!(dns::order_srv(excessive).is_err());
}
