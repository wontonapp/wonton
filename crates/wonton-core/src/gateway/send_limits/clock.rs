use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// Unix 毫秒。测试注入假的时钟，不许 sleep。
pub(crate) type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

pub(crate) fn system_clock() -> Clock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("系统时间在 Unix 纪元之前")
            .as_millis() as u64
    })
}
